use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;
#[cfg(any(desktop, target_os = "android"))]
use tauri::Emitter;
use url::Url;

// Suprlogs updates come from its own repository, never from upstream.
// Build-time env vars can still override these defaults.
const LATEST_MANIFEST_URL: &str = match option_env!("SUPRLOGS_UPDATE_MANIFEST_URL") {
  Some(v) => v,
  None => "",
};
const GITHUB_LATEST_API_URL: &str = match option_env!("SUPRLOGS_UPDATE_API_URL") {
  Some(v) => v,
  None => "https://api.github.com/repos/suprlearning/suprlogs/releases/latest",
};
const RELEASES_PAGE_URL: &str = match option_env!("SUPRLOGS_RELEASES_PAGE_URL") {
  Some(v) => v,
  None => "https://github.com/suprlearning/suprlogs/releases",
};

static UPDATE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct UpdateLockGuard;

impl UpdateLockGuard {
  fn try_acquire() -> Result<Self, String> {
    if UPDATE_IN_FLIGHT
      .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
      .is_err()
    {
      return Err("已有更新任务正在进行中".to_string());
    }
    Ok(Self)
  }
}

impl Drop for UpdateLockGuard {
  fn drop(&mut self) {
    UPDATE_IN_FLIGHT.store(false, Ordering::SeqCst);
  }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
  pub current_version: String,
  pub latest_version: String,
  pub has_update: bool,
  pub release_notes: String,
  pub pub_date: Option<String>,
  pub download_url: Option<String>,
  pub sha256: Option<String>,
  pub filename: Option<String>,
  pub size: Option<u64>,
  pub release_page_url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateRequest {
  pub version: String,
  pub download_url: String,
  pub sha256: Option<String>,
  pub filename: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateOutcome {
  pub status: String,
  pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
  pub stage: String,
  pub downloaded: u64,
  pub total: Option<u64>,
  pub percent: Option<u8>,
  pub message: String,
}

#[derive(Debug, Deserialize)]
struct LatestManifest {
  version: String,
  #[serde(default)]
  notes: String,
  #[serde(default)]
  pub_date: Option<String>,
  #[serde(default)]
  release_page_url: Option<String>,
  #[serde(default)]
  platforms: HashMap<String, LatestPlatformAsset>,
}

#[derive(Debug, Deserialize)]
struct LatestPlatformAsset {
  url: String,
  #[serde(default)]
  sha256: Option<String>,
  #[serde(default)]
  filename: Option<String>,
  #[serde(default)]
  size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
  tag_name: String,
  #[serde(default)]
  body: Option<String>,
  #[serde(default)]
  published_at: Option<String>,
  #[serde(default)]
  html_url: Option<String>,
  #[serde(default)]
  assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
  name: String,
  browser_download_url: String,
  size: u64,
  #[serde(default)]
  digest: Option<String>,
}

fn clean_version(raw: &str) -> &str {
  raw.trim().trim_start_matches(['v', 'V'])
}

#[derive(Debug, Eq, PartialEq)]
struct ParsedVersion {
  nums: Vec<u64>,
  is_prerelease: bool,
}

fn parse_version(raw: &str) -> ParsedVersion {
  let no_prefix = clean_version(raw);
  let no_build = no_prefix.split('+').next().unwrap_or(no_prefix);
  let (core, is_prerelease) = match no_build.split_once('-') {
    Some((c, pre)) => (c, !pre.trim().is_empty()),
    None => (no_build, false),
  };
  let nums = core
    .split('.')
    .map(|seg| seg.trim().parse::<u64>().unwrap_or(0))
    .collect();
  ParsedVersion { nums, is_prerelease }
}

fn is_newer_version(current: &str, latest: &str) -> bool {
  let c = parse_version(current);
  let l = parse_version(latest);
  let max_len = c.nums.len().max(l.nums.len());
  for i in 0..max_len {
    let cv = *c.nums.get(i).unwrap_or(&0);
    let lv = *l.nums.get(i).unwrap_or(&0);
    if lv != cv {
      return lv > cv;
    }
  }
  c.is_prerelease && !l.is_prerelease
}

fn is_allowed_github_host(host: &str) -> bool {
  let lower = host.to_ascii_lowercase();
  lower == "github.com"
    || lower.ends_with(".github.com")
    || lower == "githubusercontent.com"
    || lower.ends_with(".githubusercontent.com")
}

fn validate_download_url(raw: &str) -> Result<Url, String> {
  let parsed = Url::parse(raw.trim()).map_err(|_| "无效的更新包下载地址".to_string())?;
  if parsed.scheme() != "https" {
    return Err("仅允许通过 HTTPS 下载更新包".to_string());
  }
  let host = parsed.host_str().ok_or_else(|| "更新地址缺少主机名".to_string())?;
  if !is_allowed_github_host(host) {
    return Err(format!("不支持的更新源主机: {host}"));
  }
  Ok(parsed)
}

fn sanitize_filename(raw: Option<&str>, fallback: &str) -> String {
  let base = raw
    .unwrap_or("")
    .rsplit(['/', '\\'])
    .next()
    .unwrap_or("")
    .trim();
  let cleaned: String = base
    .chars()
    .map(|c| {
      if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
        c
      } else {
        '_'
      }
    })
    .collect();
  let trimmed = cleaned.trim_start_matches('.').to_string();
  if trimmed.is_empty() || trimmed == ".." {
    fallback.to_string()
  } else {
    trimmed
  }
}

fn default_filename_for_platform(version: &str, url: &str) -> String {
  let from_url = Url::parse(url)
    .ok()
    .and_then(|u| u.path_segments().and_then(|mut s| s.next_back().map(str::to_string)));
  if let Some(name) = from_url {
    if !name.trim().is_empty() {
      return sanitize_filename(Some(&name), "update.bin");
    }
  }
  let ver = clean_version(version);
  match crate::platform::current_platform_name() {
    "macos" => format!("suprlogs-{ver}-macos.app.tar.gz"),
    "windows" => format!("suprlogs-{ver}-windows-setup.exe"),
    "android" => format!("suprlogs-{ver}-android.apk"),
    "ios" => "suprlogs-ios-unsigned.ipa".to_string(),
    _ => format!("suprlogs-{ver}.bin"),
  }
}

fn select_github_asset<'a>(assets: &'a [GithubAsset], platform: &str) -> Option<&'a GithubAsset> {
  match platform {
    "macos" => assets
      .iter()
      .find(|a| a.name.to_ascii_lowercase().ends_with(".app.tar.gz"))
      .or_else(|| {
        assets
          .iter()
          .find(|a| a.name.to_ascii_lowercase().ends_with(".dmg"))
      }),
    "windows" => assets
      .iter()
      .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
      .or_else(|| {
        assets
          .iter()
          .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
      }),
    "android" => select_android_asset(assets, std::env::consts::ARCH),
    "ios" => assets
      .iter()
      .find(|a| a.name.to_ascii_lowercase().ends_with("-ios-unsigned.ipa"))
      .or_else(|| {
        assets
          .iter()
          .find(|a| a.name.to_ascii_lowercase().ends_with(".ipa"))
      }),
    _ => None,
  }
}

/// Pilih APK Android sesuai arsitektur proses yang sedang berjalan.
///
/// `std::env::consts::ARCH` adalah arsitektur biner native yang dimuat
/// Android untuk proses ini, jadi ia mencerminkan ABI perangkat secara
/// andal: APK universal memuat library arm64-v8a, sehingga di HP 64-bit
/// proses berjalan sebagai "aarch64" dan aman menerima APK split arm64
/// (~72 MB, bukan universal ~278 MB). Di HP 32-bit proses berjalan
/// sebagai "arm", di emulator/Chromebook x86 sebagai "x86"/"x86_64" —
/// semuanya tetap menerima universal. Arsitektur tak dikenal juga jatuh
/// ke universal. Kalau asset arm64 tidak ada di release (release lama),
/// universal tetap dipilih sebagai cadangan.
fn select_android_asset<'a>(assets: &'a [GithubAsset], arch: &str) -> Option<&'a GithubAsset> {
  if arch == "aarch64" {
    if let Some(arm64) = assets.iter().find(|a| {
      let name = a.name.to_ascii_lowercase();
      name.contains("arm64") && name.ends_with(".apk")
    }) {
      return Some(arm64);
    }
  }
  assets
    .iter()
    .find(|a| {
      a.name
        .to_ascii_lowercase()
        .ends_with("universal-release.apk")
    })
    .or_else(|| {
      assets.iter().find(|a| {
        let name = a.name.to_ascii_lowercase();
        name.ends_with("-release.apk") && !name.contains("arm64")
      })
    })
    .or_else(|| {
      assets.iter().find(|a| {
        let name = a.name.to_ascii_lowercase();
        name.ends_with(".apk") && !name.contains("arm64")
      })
    })
}

fn extract_sha256_digest(raw: Option<&str>) -> Option<String> {
  let clean = raw?.trim();
  if clean.is_empty() {
    return None;
  }
  let hex = clean
    .strip_prefix("sha256:")
    .or_else(|| clean.strip_prefix("SHA256:"))
    .unwrap_or(clean)
    .trim();
  if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
    Some(hex.to_ascii_lowercase())
  } else {
    None
  }
}

fn build_http_client(user_agent: &str, timeout_secs: u64) -> Result<reqwest::Client, String> {
  crate::platform::new_reqwest_client_builder()
    .user_agent(user_agent)
    .connect_timeout(std::time::Duration::from_secs(15))
    .timeout(std::time::Duration::from_secs(timeout_secs))
    .redirect(reqwest::redirect::Policy::limited(10))
    .build()
    .map_err(|e| format!("创建网络客户端失败: {e}"))
}

async fn fetch_text_with_status(
  app: &AppHandle,
  url: &str,
  user_agent: &str,
  accept: Option<&str>,
) -> Result<(u16, String), String> {
  #[cfg(desktop)]
  {
    let _ = app;
    let client = build_http_client(user_agent, 25)?;
    let mut req = client.get(url);
    if let Some(acc) = accept {
      req = req.header("Accept", acc);
    }
    let resp = req
      .send()
      .await
      .map_err(|e| format!("检查更新网络请求失败: {e}"))?;
    if resp.url().scheme() != "https" {
      return Err("更新响应重定向到了非 HTTPS 地址".to_string());
    }
    let status = resp.status().as_u16();
    let body = resp
      .text()
      .await
      .map_err(|e| format!("读取更新响应内容失败: {e}"))?;
    Ok((status, body))
  }

  #[cfg(mobile)]
  {
    let res = crate::platform::mobile::fetch_text(app, url, user_agent, accept).await?;
    Ok((res.status, res.body))
  }
}

pub async fn check_for_updates(app: &AppHandle) -> Result<UpdateCheckResult, String> {
  let current_version = app.package_info().version.to_string();
  let platform_key = crate::platform::current_platform_name();
  let user_agent = format!("suprlogs/{current_version}");

  if LATEST_MANIFEST_URL.trim().is_empty() && GITHUB_LATEST_API_URL.trim().is_empty() {
    return Ok(UpdateCheckResult {
      current_version: current_version.clone(),
      latest_version: current_version,
      has_update: false,
      release_notes: "更新源尚未配置。Suprlogs 不会从上游仓库自动更新。".to_string(),
      pub_date: None,
      download_url: None,
      sha256: None,
      filename: None,
      size: None,
      release_page_url: RELEASES_PAGE_URL.to_string(),
    });
  }

  if !LATEST_MANIFEST_URL.trim().is_empty() {
    if let Ok((200..=299, body)) =
      fetch_text_with_status(app, LATEST_MANIFEST_URL, &user_agent, Some("application/json")).await
    {
    if let Ok(manifest) = serde_json::from_str::<LatestManifest>(&body) {
      let latest_version = clean_version(&manifest.version).to_string();
      let asset = manifest.platforms.get(platform_key);
      let has_update = is_newer_version(&current_version, &latest_version);
      return Ok(UpdateCheckResult {
        current_version,
        latest_version: if latest_version.is_empty() {
          app.package_info().version.to_string()
        } else {
          latest_version
        },
        has_update,
        release_notes: manifest.notes,
        pub_date: manifest.pub_date,
        download_url: asset.map(|a| a.url.clone()),
        sha256: asset.and_then(|a| extract_sha256_digest(a.sha256.as_deref())),
        filename: asset.and_then(|a| a.filename.clone()),
        size: asset.and_then(|a| a.size),
        release_page_url: manifest
          .release_page_url
          .unwrap_or_else(|| RELEASES_PAGE_URL.to_string()),
      });
      }
    }
  }

  if GITHUB_LATEST_API_URL.trim().is_empty() {
    return Ok(UpdateCheckResult {
      current_version: current_version.clone(),
      latest_version: current_version,
      has_update: false,
      release_notes: "更新源尚未配置。Suprlogs 不会从上游仓库自动更新。".to_string(),
      pub_date: None,
      download_url: None,
      sha256: None,
      filename: None,
      size: None,
      release_page_url: RELEASES_PAGE_URL.to_string(),
    });
  }

  let (status, body) = fetch_text_with_status(
    app,
    GITHUB_LATEST_API_URL,
    &user_agent,
    Some("application/vnd.github+json"),
  )
  .await?;

  if status == 404 {
    return Ok(UpdateCheckResult {
      current_version: current_version.clone(),
      latest_version: current_version,
      has_update: false,
      release_notes: "当前仓库尚未发布任何 GitHub Release 版本。".to_string(),
      pub_date: None,
      download_url: None,
      sha256: None,
      filename: None,
      size: None,
      release_page_url: RELEASES_PAGE_URL.to_string(),
    });
  }

  if !(200..=299).contains(&status) {
    return Err(format!("检查更新失败（GitHub API HTTP {status}）"));
  }

  let release: GithubRelease =
    serde_json::from_str(&body).map_err(|e| format!("解析更新信息失败: {e}"))?;
  let latest_version = clean_version(&release.tag_name).to_string();
  let has_update = is_newer_version(&current_version, &latest_version);
  let asset = select_github_asset(&release.assets, platform_key);

  Ok(UpdateCheckResult {
    current_version: current_version.clone(),
    latest_version: if latest_version.is_empty() {
      current_version
    } else {
      latest_version
    },
    has_update,
    release_notes: release.body.unwrap_or_default(),
    pub_date: release.published_at,
    download_url: asset.map(|a| a.browser_download_url.clone()),
    sha256: asset.and_then(|a| extract_sha256_digest(a.digest.as_deref())),
    filename: asset.map(|a| a.name.clone()),
    size: asset.map(|a| a.size),
    release_page_url: release
      .html_url
      .unwrap_or_else(|| RELEASES_PAGE_URL.to_string()),
  })
}

#[cfg(any(desktop, target_os = "android"))]
fn emit_progress(
  app: &AppHandle,
  stage: &str,
  downloaded: u64,
  total: Option<u64>,
  percent: Option<u8>,
  message: &str,
) {
  let _ = app.emit(
    "update-progress",
    UpdateProgressEvent {
      stage: stage.to_string(),
      downloaded,
      total,
      percent,
      message: message.to_string(),
    },
  );
}

#[cfg(desktop)]
async fn download_to_updates_cache(
  app: &AppHandle,
  url: &str,
  expected_sha256: Option<&str>,
  filename: &str,
  user_agent: &str,
) -> Result<(std::path::PathBuf, u64), String> {
  use sha2::{Digest, Sha256};
  use std::io::Write;
  use tauri::Manager;

  let cache_root = app
    .path()
    .app_cache_dir()
    .map_err(|e| format!("获取缓存目录失败: {e}"))?;
  let updates_dir = cache_root.join("updates");
  std::fs::create_dir_all(&updates_dir).map_err(|e| format!("创建更新目录失败: {e}"))?;

  let dest_path = updates_dir.join(filename);
  let expected_hex = extract_sha256_digest(expected_sha256);

  if let Some(ref want) = expected_hex {
    if dest_path.is_file() {
      if let Ok(actual) = compute_file_sha256_hex(&dest_path) {
        if actual == *want {
          let len = std::fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
          return Ok((dest_path, len));
        }
      }
    }
  }

  let part_path = updates_dir.join(format!("{filename}.part"));
  let _ = std::fs::remove_file(&part_path);

  emit_progress(app, "downloading", 0, None, Some(0), "正在连接下载服务器...");

  let client = build_http_client(user_agent, 600)?;
  let mut resp = client
    .get(url)
    .send()
    .await
    .map_err(|e| format!("下载更新包失败: {e}"))?;

  if resp.url().scheme() != "https" {
    return Err("下载响应重定向到了非 HTTPS 地址".to_string());
  }
  if !resp.status().is_success() {
    return Err(format!("下载更新包失败（HTTP {}）", resp.status().as_u16()));
  }

  let total = resp.content_length().filter(|&n| n > 0);
  let mut file =
    std::fs::File::create(&part_path).map_err(|e| format!("创建临时更新文件失败: {e}"))?;
  let mut hasher = Sha256::new();
  let mut downloaded: u64 = 0;
  let mut last_emit = std::time::Instant::now();
  let mut last_percent: Option<u8> = None;

  while let Some(chunk) = resp
    .chunk()
    .await
    .map_err(|e| {
      let _ = std::fs::remove_file(&part_path);
      format!("读取下载数据失败: {e}")
    })?
  {
    file.write_all(&chunk).map_err(|e| {
      let _ = std::fs::remove_file(&part_path);
      format!("写入临时更新文件失败: {e}")
    })?;
    hasher.update(&chunk);
    downloaded = downloaded.saturating_add(chunk.len() as u64);

    let pct = total.map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8);
    if last_emit.elapsed() >= std::time::Duration::from_millis(150) || (pct.is_some() && pct != last_percent) {
      last_emit = std::time::Instant::now();
      last_percent = pct;
      emit_progress(app, "downloading", downloaded, total, pct, "正在下载更新包...");
    }
  }

  file.flush().map_err(|e| format!("刷新缓存失败: {e}"))?;
  drop(file);

  emit_progress(
    app,
    "verifying",
    downloaded,
    total.or(Some(downloaded)),
    Some(100),
    "正在校验更新包完整性...",
  );

  let actual_hex = format!("{:x}", hasher.finalize());
  if let Some(want) = expected_hex {
    if actual_hex != want {
      let _ = std::fs::remove_file(&part_path);
      return Err("更新包 SHA-256 校验失败，请重试".to_string());
    }
  }

  if dest_path.exists() {
    let _ = std::fs::remove_file(&dest_path);
  }
  std::fs::rename(&part_path, &dest_path).map_err(|e| {
    let _ = std::fs::remove_file(&part_path);
    format!("保存更新包失败: {e}")
  })?;

  if let Ok(entries) = std::fs::read_dir(&updates_dir) {
    for entry in entries.flatten() {
      let p = entry.path();
      if p != dest_path {
        if p.is_dir() {
          let _ = std::fs::remove_dir_all(&p);
        } else {
          let _ = std::fs::remove_file(&p);
        }
      }
    }
  }

  Ok((dest_path, downloaded))
}

#[cfg(any(desktop, target_os = "android"))]
fn compute_file_sha256_hex(path: &std::path::Path) -> Result<String, std::io::Error> {
  use sha2::{Digest, Sha256};
  use std::io::Read;

  let mut file = std::fs::File::open(path)?;
  let mut hasher = Sha256::new();
  let mut buf = [0u8; 16 * 1024];
  loop {
    let n = file.read(&mut buf)?;
    if n == 0 {
      break;
    }
    hasher.update(&buf[..n]);
  }
  Ok(format!("{:x}", hasher.finalize()))
}

/// Terjemahkan error jaringan mentah (reqwest / Kotlin HttpURLConnection)
/// ke pesan Bahasa Indonesia yang bisa ditindaklanjuti pengguna.
/// Lihat docs/updater-087.md untuk latar belakang alur Android.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn map_android_download_error(raw: &str) -> String {
  let lower = raw.to_ascii_lowercase();
  let contains_any = |needles: &[&str]| needles.iter().any(|n| lower.contains(n));
  if contains_any(&[
    "socketexception",
    "error sending request",
    "connection abort",
    "connection reset",
    "broken pipe",
    "unexpected end of stream",
    "software caused connection abort",
    "eof",
  ]) {
    "Koneksi terputus di tengah unduhan. Periksa sinyal/Wi-Fi, lalu ketuk lagi — unduhan akan dilanjutkan dari posisi terakhir, bukan dari awal.".to_string()
  } else if contains_any(&["timeout", "timed out", "超时"]) {
    "Unduhan kehabisan waktu (timeout). Jaringan sedang lambat; ketuk lagi untuk melanjutkan unduhan dari posisi terakhir.".to_string()
  } else if contains_any(&[
    "unknownhost",
    "unknown host",
    "failed to lookup",
    "dns",
    "nodename nor servname",
  ]) {
    "Tidak bisa menemukan server unduhan (DNS gagal). Periksa koneksi internet atau coba jaringan lain, lalu ketuk lagi.".to_string()
  } else if contains_any(&["ssl", "tls", "certificate", "handshake"]) {
    "Koneksi aman (TLS) ke server unduhan gagal. Periksa tanggal/jam perangkat dan koneksi internet, lalu ketuk lagi.".to_string()
  } else if contains_any(&["connection refused"]) {
    "Server unduhan menolak koneksi. Tunggu sebentar lalu ketuk lagi.".to_string()
  } else if contains_any(&["network is unreachable", "no route to host", "unreachable"]) {
    "Tidak ada koneksi internet yang bisa dipakai. Aktifkan data/Wi-Fi, lalu ketuk lagi.".to_string()
  } else if contains_any(&["下载", "网络", "连接"]) {
    // Pesan bawaan plugin Kotlin masih berbahasa Mandarin/Inggris.
    "Unduhan pembaruan gagal karena masalah jaringan. Ketuk lagi untuk mencoba melanjutkan unduhan.".to_string()
  } else {
    format!("Unduhan pembaruan gagal: {raw}")
  }
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn android_download_fallback_hint() -> String {
  format!(
    "Kalau tetap gagal, unduh APK manual lewat browser dari {RELEASES_PAGE_URL} atau tautan Lynk resmi dari admin, lalu pasang file-nya langsung."
  )
}

/// Parse header Content-Range: "bytes <start>-<end>/<total|*>".
/// Mengembalikan (start, total) bila bisa dibaca.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn parse_content_range(raw: &str) -> (Option<u64>, Option<u64>) {
  let Some((range, total)) = raw.trim().split_once('/') else {
    return (None, None);
  };
  let start = range
    .trim()
    .strip_prefix("bytes")
    .map(str::trim)
    .and_then(|r| r.split('-').next())
    .and_then(|s| s.trim().parse::<u64>().ok());
  let total = total.trim().parse::<u64>().ok();
  (start, total)
}

// Suprlogs 0.8.7: unduhan APK Android dipindah dari plugin Kotlin
// (AccountSessionPlugin.downloadAndInstallApk, yang menghapus file .part
// setiap gagal) ke Rust di sini supaya bisa resume HTTP Range + retry.
// Setelah file utuh dan SHA-256 cocok, plugin Kotlin tetap dipanggil untuk
// membuka pemasang sistem; plugin melihat file final dengan SHA yang sama
// di cacheDir/updates dan melewati unduhannya sendiri (canReuse). Kalau
// path cache ternyata berbeda, plugin mengunduh ulang seperti perilaku lama
// (tidak rusak, hanya tidak hemat). Foreground service TIDAK bisa dibuat
// dari updater.rs saja — lihat docs/updater-087.md.
#[cfg(target_os = "android")]
async fn download_apk_resumable(
  app: &AppHandle,
  url: &str,
  expected_sha256: Option<&str>,
  filename: &str,
  user_agent: &str,
) -> Result<String, String> {
  use sha2::{Digest, Sha256};
  use std::io::{Read, Write};
  use tauri::Manager;

  // Percobaan awal + 9x retry, backoff 2/5/10/20/30 detik lalu 30 detik.
  // Jendela retry sengaja panjang (~3 menit): saat aplikasi dipindah ke
  // latar, Android bisa membekukan jaringan/proses sesaat; retry yang
  // terlalu singkat habis selagi di latar lalu error tampil ke pengguna
  // (keluhan 0.8.7->0.8.8 "error kalau tab-nya pindah"). Dengan jendela
  // panjang + foreground service, unduhan lanjut sendiri begitu jaringan
  // kembali, tanpa pengguna mengetuk ulang. Resume Range membuat setiap
  // percobaan melanjutkan dari posisi terakhir.
  const MAX_ATTEMPTS: u32 = 10;

  let cache_root = app
    .path()
    .app_cache_dir()
    .map_err(|e| format!("Tidak bisa membuka folder cache untuk unduhan: {e}"))?;
  let updates_dir = cache_root.join("updates");
  std::fs::create_dir_all(&updates_dir)
    .map_err(|e| format!("Tidak bisa membuat folder unduhan pembaruan: {e}"))?;

  let dest_path = updates_dir.join(filename);
  let part_path = updates_dir.join(format!("{filename}.part"));
  // Sidecar kecil: baris 1 URL, baris 2 SHA-256 yang diharapkan (boleh
  // kosong), baris 3 ETag. Nama asset sama antarversi, jadi .part lama dari
  // versi lain tidak boleh di-resume membabi buta.
  let meta_path = updates_dir.join(format!("{filename}.part.meta"));
  let expected_hex = extract_sha256_digest(expected_sha256);

  if let Some(ref want) = expected_hex {
    if dest_path.is_file() {
      if let Ok(actual) = compute_file_sha256_hex(&dest_path) {
        if actual == *want {
          return Ok(actual);
        }
      }
    }
  }

  let read_meta = |meta_path: &std::path::Path| -> (String, String, String) {
    let text = std::fs::read_to_string(meta_path).unwrap_or_default();
    let mut lines = text.lines();
    (
      lines.next().unwrap_or("").trim().to_string(),
      lines.next().unwrap_or("").trim().to_string(),
      lines.next().unwrap_or("").trim().to_string(),
    )
  };
  // Offset resume yang aman: hanya bila .part memang milik URL (dan SHA) ini.
  let safe_resume_offset = |part_path: &std::path::Path, meta_path: &std::path::Path| -> u64 {
    let (meta_url, meta_sha, _etag) = read_meta(meta_path);
    let sha_ok = match &expected_hex {
      Some(want) => meta_sha.is_empty() || &meta_sha == want,
      None => true,
    };
    if meta_url != url || !sha_ok {
      return 0;
    }
    std::fs::metadata(part_path).map(|m| m.len()).unwrap_or(0)
  };

  // Klien unduhan tanpa timeout total: timeout total 600 detik bisa
  // membunuh unduhan besar di jaringan lambat. Yang dijaga hanya jeda
  // antar-chunk (read_timeout 60 detik) dan koneksi awal (15 detik);
  // chunk yang macet >60 detik dianggap putus dan di-retry dengan resume.
  let client = crate::platform::new_reqwest_client_builder()
    .user_agent(user_agent)
    .connect_timeout(std::time::Duration::from_secs(15))
    .read_timeout(std::time::Duration::from_secs(60))
    .redirect(reqwest::redirect::Policy::limited(10))
    .build()
    .map_err(|e| {
      format!(
        "Tidak bisa menyiapkan pengunduh: {}",
        map_android_download_error(&e.to_string())
      )
    })?;

  let mut last_error = "Unduhan pembaruan gagal.".to_string();

  for attempt in 1..=MAX_ATTEMPTS {
    if attempt > 1 {
      let backoff_secs = match attempt {
        2 => 2,
        3 => 5,
        4 => 10,
        5 => 20,
        _ => 30,
      };
      emit_progress(
        app,
        "downloading",
        safe_resume_offset(&part_path, &meta_path),
        None,
        None,
        &format!("Koneksi bermasalah, mencoba lagi dalam {backoff_secs} detik..."),
      );
      tokio::time::sleep(std::time::Duration::from_secs(backoff_secs)).await;
    }

    let offset = safe_resume_offset(&part_path, &meta_path);
    let (_meta_url, _meta_sha, meta_etag) = read_meta(&meta_path);

    emit_progress(
      app,
      "downloading",
      offset,
      None,
      None,
      if offset > 0 {
        "Melanjutkan unduhan pembaruan dari posisi terakhir..."
      } else {
        "Menghubungi server unduhan..."
      },
    );

    let mut request = client.get(url);
    if offset > 0 {
      request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
      if !meta_etag.is_empty() {
        request = request.header(reqwest::header::IF_RANGE, meta_etag.as_str());
      }
    }

    let mut resp = match request.send().await {
      Ok(resp) => resp,
      Err(e) => {
        // File .part sengaja TIDAK dihapus: percobaan berikutnya resume.
        let raw = if e.is_timeout() {
          format!("timeout: {e}")
        } else {
          e.to_string()
        };
        last_error = map_android_download_error(&raw);
        continue;
      }
    };

    if resp.url().scheme() != "https" {
      return Err(format!(
        "Server unduhan mengalihkan ke alamat non-HTTPS, unduhan dibatalkan demi keamanan. {}",
        android_download_fallback_hint()
      ));
    }

    let status = resp.status();

    if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && offset > 0 {
      // .part mungkin sudah utuh (putus tepat sebelum rename) atau basi.
      if let Some(ref want) = expected_hex {
        if let Ok(actual) = compute_file_sha256_hex(&part_path) {
          if actual == *want {
            if dest_path.exists() {
              let _ = std::fs::remove_file(&dest_path);
            }
            std::fs::rename(&part_path, &dest_path).map_err(|e| {
              format!("Tidak bisa menyimpan file pembaruan: {e}")
            })?;
            let _ = std::fs::remove_file(&meta_path);
            return Ok(actual);
          }
        }
      }
      let _ = std::fs::remove_file(&part_path);
      let _ = std::fs::remove_file(&meta_path);
      last_error =
        "File unduhan sebagian sudah tidak cocok dengan server, unduhan dimulai ulang.".to_string();
      continue;
    }

    if status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
      last_error = format!(
        "Server unduhan sedang bermasalah (HTTP {}). Tunggu sebentar lalu ketuk lagi.",
        status.as_u16()
      );
      continue;
    }
    if !status.is_success() {
      return Err(format!(
        "Server menolak unduhan pembaruan (HTTP {}). {}",
        status.as_u16(),
        android_download_fallback_hint()
      ));
    }

    // 206 = resume diterima; 200 saat meminta Range = server tidak
    // mendukung resume (atau If-Range tidak cocok) -> mulai ulang aman
    // dengan menimpa .part dari nol, jangan menempel di belakang.
    let appending = offset > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
    let mut downloaded: u64 = if appending { offset } else { 0 };

    let (range_start, range_total) = resp
      .headers()
      .get(reqwest::header::CONTENT_RANGE)
      .and_then(|v| v.to_str().ok())
      .map(parse_content_range)
      .unwrap_or((None, None));
    if appending && range_start != Some(offset) {
      let _ = std::fs::remove_file(&part_path);
      let _ = std::fs::remove_file(&meta_path);
      last_error =
        "Server mengirim lanjutan unduhan dari posisi yang salah, unduhan dimulai ulang."
          .to_string();
      continue;
    }
    let total = range_total.or_else(|| {
      resp
        .content_length()
        .filter(|&n| n > 0)
        .map(|n| downloaded.saturating_add(n))
    });

    // Simpan meta sebelum streaming supaya .part yang tertinggal karena
    // aplikasi ditutup tetap bisa di-resume pada ketukan berikutnya.
    let etag = resp
      .headers()
      .get(reqwest::header::ETAG)
      .and_then(|v| v.to_str().ok())
      .unwrap_or("")
      .to_string();
    let _ = std::fs::write(
      &meta_path,
      format!("{url}\n{}\n{etag}\n", expected_hex.clone().unwrap_or_default()),
    );

    let mut hasher = Sha256::new();
    if appending {
      // SHA harus mencakup awalan yang sudah terunduh sebelumnya.
      let mut existing = match std::fs::File::open(&part_path) {
        Ok(f) => f,
        Err(e) => {
          last_error = format!("Tidak bisa membaca file unduhan sebagian: {e}");
          continue;
        }
      };
      let mut buf = [0u8; 16 * 1024];
      loop {
        match existing.read(&mut buf) {
          Ok(0) => break,
          Ok(n) => hasher.update(&buf[..n]),
          Err(e) => {
            return Err(format!(
              "Tidak bisa membaca file unduhan sebagian: {e}. {}",
              android_download_fallback_hint()
            ));
          }
        }
      }
    }

    let file_result = if appending {
      std::fs::OpenOptions::new().append(true).open(&part_path)
    } else {
      std::fs::File::create(&part_path)
    };
    let mut file = match file_result {
      Ok(f) => f,
      Err(e) => {
        return Err(format!(
          "Tidak bisa menulis file unduhan (penyimpanan penuh?): {e}. {}",
          android_download_fallback_hint()
        ));
      }
    };

    let mut stream_error: Option<String> = None;
    let mut last_emit = std::time::Instant::now();
    let mut last_percent: Option<u8> = None;
    let mut last_notified_percent: Option<u8> = None;
    loop {
      match resp.chunk().await {
        Ok(Some(chunk)) => {
          if let Err(e) = file.write_all(&chunk) {
            let _ = file.flush();
            return Err(format!(
              "Tidak bisa menulis file unduhan (penyimpanan penuh?): {e}. {}",
              android_download_fallback_hint()
            ));
          }
          hasher.update(&chunk);
          downloaded = downloaded.saturating_add(chunk.len() as u64);
          let pct = total.map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8);
          if last_emit.elapsed() >= std::time::Duration::from_millis(150)
            || (pct.is_some() && pct != last_percent)
          {
            last_emit = std::time::Instant::now();
            last_percent = pct;
            emit_progress(app, "downloading", downloaded, total, pct, "Mengunduh pembaruan...");
          }
          // Perbarui persen di notifikasi foreground service, hanya saat
          // persen berubah supaya tidak membanjiri plugin.
          if pct.is_some() && pct != last_notified_percent {
            last_notified_percent = pct;
            let app_clone = app.clone();
            let percent = pct.unwrap_or(0) as i32;
            tauri::async_runtime::spawn(async move {
              crate::platform::mobile::start_update_download_service(&app_clone, percent).await;
            });
          }
        }
        Ok(None) => break,
        Err(e) => {
          let raw = if e.is_timeout() {
            format!("timeout: {e}")
          } else {
            e.to_string()
          };
          stream_error = Some(map_android_download_error(&raw));
          break;
        }
      }
    }
    let _ = file.flush();
    let _ = file.sync_all();
    drop(file);

    if let Some(err) = stream_error {
      // .part dipertahankan untuk resume pada percobaan berikutnya.
      last_error = err;
      continue;
    }
    if let Some(t) = total {
      if downloaded < t {
        last_error =
          "Unduhan terputus sebelum selesai. Ketuk lagi untuk melanjutkannya.".to_string();
        continue;
      }
    }

    emit_progress(
      app,
      "verifying",
      downloaded,
      total.or(Some(downloaded)),
      Some(100),
      "Memeriksa keutuhan file pembaruan...",
    );
    let actual_hex = format!("{:x}", hasher.finalize());
    if let Some(ref want) = expected_hex {
      if actual_hex != *want {
        // File rusak/basi: jangan di-resume lagi, buang supaya bersih.
        let _ = std::fs::remove_file(&part_path);
        let _ = std::fs::remove_file(&meta_path);
        return Err(format!(
          "File pembaruan rusak (SHA-256 tidak cocok), unduhan dibuang. Ketuk lagi untuk mengunduh ulang. {}",
          android_download_fallback_hint()
        ));
      }
    }

    if dest_path.exists() {
      let _ = std::fs::remove_file(&dest_path);
    }
    std::fs::rename(&part_path, &dest_path).map_err(|e| {
      format!(
        "Tidak bisa menyimpan file pembaruan: {e}. {}",
        android_download_fallback_hint()
      )
    })?;
    let _ = std::fs::remove_file(&meta_path);
    emit_progress(
      app,
      "downloading",
      downloaded,
      total.or(Some(downloaded)),
      Some(100),
      "Unduhan selesai, membuka pemasang...",
    );
    return Ok(actual_hex);
  }

  Err(format!(
    "{last_error} Unduhan sebagian tersimpan di perangkat, jadi ketukan berikutnya melanjutkan, bukan mengulang dari awal. {}",
    android_download_fallback_hint()
  ))
}

#[cfg(target_os = "macos")]
fn find_current_app_bundle() -> Option<std::path::PathBuf> {
  let exe = std::env::current_exe().ok()?;
  let mut cur = exe.as_path();
  while let Some(parent) = cur.parent() {
    if parent
      .extension()
      .and_then(|s| s.to_str())
      .map(|ext| ext.eq_ignore_ascii_case("app"))
      .unwrap_or(false)
    {
      return Some(parent.to_path_buf());
    }
    cur = parent;
  }
  None
}

#[cfg(target_os = "macos")]
fn has_write_permission(dir: &std::path::Path) -> bool {
  let probe = dir.join(format!(".maam-write-probe-{}", std::process::id()));
  match std::fs::OpenOptions::new()
    .write(true)
    .create_new(true)
    .open(&probe)
  {
    Ok(_) => {
      let _ = std::fs::remove_file(&probe);
      true
    }
    Err(_) => false,
  }
}

#[cfg(target_os = "macos")]
async fn install_macos_update(
  app: &AppHandle,
  dest_path: &std::path::Path,
  downloaded: u64,
) -> Result<InstallUpdateOutcome, String> {
  let lower_name = dest_path
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();

  if lower_name.ends_with(".dmg") {
    open::that_detached(dest_path).map_err(|e| format!("打开 DMG 安装包失败: {e}"))?;
    let msg = "已打开 DMG 镜像，请将应用拖入 Applications 完成覆盖安装";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  }

  emit_progress(
    app,
    "installing",
    downloaded,
    Some(downloaded),
    Some(100),
    "正在解压新版本应用...",
  );

  let parent_dir = dest_path
    .parent()
    .ok_or_else(|| "更新包路径异常".to_string())?
    .to_path_buf();
  let extract_dir = parent_dir.join(format!(
    "extract-{}",
    std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .map(|d| d.as_secs())
      .unwrap_or(0)
  ));
  let archive_path = dest_path.to_path_buf();
  let extract_dir_for_task = extract_dir.clone();

  let extracted_app = tokio::task::spawn_blocking(move || -> Result<std::path::PathBuf, String> {
    if extract_dir_for_task.exists() {
      let _ = std::fs::remove_dir_all(&extract_dir_for_task);
    }
    std::fs::create_dir_all(&extract_dir_for_task)
      .map_err(|e| format!("创建解压目录失败: {e}"))?;

    let status = std::process::Command::new("/usr/bin/tar")
      .arg("-xzf")
      .arg(&archive_path)
      .arg("-C")
      .arg(&extract_dir_for_task)
      .status()
      .map_err(|e| format!("调用 tar 解压失败: {e}"))?;

    if !status.success() {
      return Err("解压更新压缩包失败".to_string());
    }

    let mut found_app = None;
    for entry in std::fs::read_dir(&extract_dir_for_task)
      .map_err(|e| format!("扫描解压目录失败: {e}"))?
      .flatten()
    {
      let p = entry.path();
      if p.is_dir()
        && p
          .extension()
          .and_then(|s| s.to_str())
          .map(|ext| ext.eq_ignore_ascii_case("app"))
          .unwrap_or(false)
      {
        found_app = Some(p);
        break;
      }
    }

    let app_bundle = found_app.ok_or_else(|| "更新包中未找到 .app 应用目录".to_string())?;
    let _ = std::process::Command::new("/usr/bin/xattr")
      .args(["-dr", "com.apple.quarantine"])
      .arg(&app_bundle)
      .status();
    Ok(app_bundle)
  })
  .await
  .map_err(|e| format!("解压任务中断: {e}"))??;

  let Some(current_app) = find_current_app_bundle() else {
    open::that_detached(&extract_dir).map_err(|e| format!("打开新版本目录失败: {e}"))?;
    let msg = "当前处于开发运行模式，已解压新版本到目录，请手动替换";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  };

  let app_parent = current_app
    .parent()
    .ok_or_else(|| "无法定位当前应用所在目录".to_string())?;
  if !has_write_permission(app_parent) {
    open::that_detached(&extract_dir).map_err(|e| format!("打开新版本目录失败: {e}"))?;
    let msg = "当前应用目录无写入权限，已打开新版本所在目录，请手动拖入替换";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  }

  let swap_script = r#"pid="$1"
src_app="$2"
dst_app="$3"
extract_dir="$4"
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 100 ]; do
  sleep 0.1
  i=$((i + 1))
done
backup="${dst_app}.maam-backup.$$"
rm -rf "$backup" 2>/dev/null || true
if [ -e "$dst_app" ]; then
  mv "$dst_app" "$backup" || exit 1
fi
if mv "$src_app" "$dst_app"; then
  rm -rf "$backup" "$extract_dir" 2>/dev/null || true
  /usr/bin/xattr -dr com.apple.quarantine "$dst_app" 2>/dev/null || true
  /usr/bin/open -n "$dst_app"
else
  if [ -e "$backup" ] && [ ! -e "$dst_app" ]; then
    mv "$backup" "$dst_app" 2>/dev/null || true
  fi
  exit 1
fi"#;

  std::process::Command::new("/bin/sh")
    .arg("-c")
    .arg(swap_script)
    .arg("_")
    .arg(std::process::id().to_string())
    .arg(&extracted_app)
    .arg(&current_app)
    .arg(&extract_dir)
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .spawn()
    .map_err(|e| format!("启动覆盖更新进程失败: {e}"))?;

  let msg = "更新已就绪，正在重启应用...";
  emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);

  let app_clone = app.clone();
  tauri::async_runtime::spawn(async move {
    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    app_clone.exit(0);
  });

  Ok(InstallUpdateOutcome {
    status: "restarting".to_string(),
    message: msg.to_string(),
  })
}

#[cfg(windows)]
async fn install_windows_update(
  app: &AppHandle,
  dest_path: &std::path::Path,
  downloaded: u64,
) -> Result<InstallUpdateOutcome, String> {
  let lower_name = dest_path
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();
  if !lower_name.ends_with(".exe") {
    return Err("不支持的 Windows 安装包格式".to_string());
  }

  emit_progress(
    app,
    "installing",
    downloaded,
    Some(downloaded),
    Some(100),
    "正在启动安装程序...",
  );

  std::process::Command::new(dest_path)
    .args(["/P", "/UPDATE", "/R"])
    .spawn()
    .map_err(|e| format!("启动安装程序失败: {e}"))?;

  let msg = "已启动安装程序，正在退出并完成替换...";
  emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);

  let app_clone = app.clone();
  tauri::async_runtime::spawn(async move {
    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    app_clone.exit(0);
  });

  Ok(InstallUpdateOutcome {
    status: "restarting".to_string(),
    message: msg.to_string(),
  })
}

pub async fn download_and_install_update(
  app: &AppHandle,
  req: InstallUpdateRequest,
) -> Result<InstallUpdateOutcome, String> {
  if LATEST_MANIFEST_URL.trim().is_empty() && GITHUB_LATEST_API_URL.trim().is_empty() {
    return Err("更新源尚未配置。Suprlogs 不会从上游仓库自动更新。".to_string());
  }
  let validated_url = validate_download_url(&req.download_url)?;
  let _guard = UpdateLockGuard::try_acquire()?;
  let current_version = app.package_info().version.to_string();
  let user_agent = format!("suprlogs/{current_version}");
  let fallback_name = default_filename_for_platform(&req.version, validated_url.as_str());
  let filename = sanitize_filename(req.filename.as_deref(), &fallback_name);

  #[cfg(target_os = "android")]
  {
    let sha = extract_sha256_digest(req.sha256.as_deref());
    // Unduh dulu di Rust (resume Range + retry, lihat download_apk_resumable),
    // lalu serahkan ke plugin Kotlin hanya untuk membuka pemasang sistem.
    // SHA hasil unduhan diteruskan supaya plugin memakai file yang sudah ada
    // (canReuse) dan tidak mengunduh ulang.
    // Foreground service + notifikasi progres (0.8.9) supaya unduhan
    // tidak mati saat pengguna pindah aplikasi atau layar mati.
    crate::platform::mobile::start_update_download_service(app, -1).await;
    let downloaded_sha = match download_apk_resumable(
      app,
      validated_url.as_str(),
      sha.as_deref(),
      &filename,
      &user_agent,
    )
    .await
    {
      Ok(hex) => hex,
      Err(err) => {
        crate::platform::mobile::stop_update_download_service(app).await;
        emit_progress(app, "error", 0, None, None, &err);
        return Err(err);
      }
    };
    crate::platform::mobile::stop_update_download_service(app).await;
    let res = crate::platform::mobile::download_and_install_apk(
      app,
      validated_url.as_str(),
      Some(downloaded_sha.as_str()),
      &filename,
      &user_agent,
    )
    .await
    .map_err(|e| {
      format!(
        "{} {}",
        map_android_download_error(&e),
        android_download_fallback_hint()
      )
    })?;
    Ok(InstallUpdateOutcome {
      status: res.status,
      message: res.message,
    })
  }

  #[cfg(target_os = "ios")]
  {
    let _ = (filename, user_agent);
    crate::platform::mobile::open_external_url(app, validated_url.as_str()).await?;
    Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: "已在 Safari 打开新版 IPA 下载地址，下载后请通过自签工具覆盖安装".to_string(),
    })
  }

  #[cfg(desktop)]
  {
    let (dest_path, downloaded) = match download_to_updates_cache(
      app,
      validated_url.as_str(),
      req.sha256.as_deref(),
      &filename,
      &user_agent,
    )
    .await
    {
      Ok(pair) => pair,
      Err(err) => {
        emit_progress(app, "error", 0, None, None, &err);
        return Err(err);
      }
    };

    #[cfg(target_os = "macos")]
    {
      match install_macos_update(app, &dest_path, downloaded).await {
        Ok(outcome) => Ok(outcome),
        Err(err) => {
          emit_progress(app, "error", downloaded, Some(downloaded), None, &err);
          Err(err)
        }
      }
    }

    #[cfg(windows)]
    {
      match install_windows_update(app, &dest_path, downloaded).await {
        Ok(outcome) => Ok(outcome),
        Err(err) => {
          emit_progress(app, "error", downloaded, Some(downloaded), None, &err);
          Err(err)
        }
      }
    }

    #[cfg(all(not(target_os = "macos"), not(windows)))]
    {
      open::that_detached(&dest_path).map_err(|e| format!("打开更新文件失败: {e}"))?;
      let msg = "已下载更新包并打开文件";
      emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
      Ok(InstallUpdateOutcome {
        status: "installer_launched".to_string(),
        message: msg.to_string(),
      })
    }
  }
}

pub async fn open_external_url(app: &AppHandle, raw_url: &str) -> Result<(), String> {
  let parsed = Url::parse(raw_url.trim()).map_err(|_| "无效的链接地址".to_string())?;
  if parsed.scheme() != "https" {
    return Err("仅支持打开 HTTPS 链接".to_string());
  }

  #[cfg(desktop)]
  {
    let _ = app;
    crate::platform::open_external_browser(parsed.as_str())
  }

  #[cfg(mobile)]
  {
    crate::platform::mobile::open_external_url(app, parsed.as_str()).await
  }
}

const COMMUNITY_QR_JSON_URL: &str = match option_env!("SUPRLOGS_COMMUNITY_CONFIG_URL") {
  Some(v) => v,
  None => "",
};
const UPSTREAM_REPOSITORY_URL: &str = "https://github.com/ldjx7/multi-agent-account-manager";
const COMMUNITY_TELEGRAM_URL: &str = "";
const MAX_QR_IMAGE_BYTES: usize = 2 * 1024 * 1024;
static COMMUNITY_QR_CACHE: tokio::sync::OnceCell<
  tokio::sync::Mutex<Option<(std::time::Instant, CommunityQrInfo)>>,
> = tokio::sync::OnceCell::const_new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityQrInfo {
  pub title: String,
  pub subtitle: String,
  pub qr_data_url: Option<String>,
  pub wechat_qr_data_url: Option<String>,
  pub wechat_id: String,
  pub telegram_url: String,
  pub group_tip: String,
  pub github_url: String,
  pub updated_at: Option<String>,
  pub source: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteCommunityConfig {
  title: Option<String>,
  subtitle: Option<String>,
  qr_url: Option<String>,
  wechat_qr_url: Option<String>,
  wechat_id: Option<String>,
  telegram_url: Option<String>,
  group_tip: Option<String>,
  github_url: Option<String>,
  updated_at: Option<String>,
}

fn fallback_community_qr() -> CommunityQrInfo {
  CommunityQrInfo {
    title: "关于 Suprlogs".to_string(),
    subtitle: "Suprlogs 是 Multi-Agent Account Manager 的印度尼西亚语本地化分支，原作者为 ldjx7。".to_string(),
    qr_data_url: None,
    wechat_qr_data_url: None,
    wechat_id: "".to_string(),
    telegram_url: COMMUNITY_TELEGRAM_URL.to_string(),
    group_tip: "Suprlogs 与原作者及任何 AI 平台均无隶属、赞助或背书关系。".to_string(),
    github_url: UPSTREAM_REPOSITORY_URL.to_string(),
    updated_at: None,
    source: "fallback".to_string(),
  }
}

fn detect_qr_mime(content_type: Option<&str>, bytes: &[u8]) -> Option<&'static str> {
  if let Some(ct) = content_type {
    let lower = ct.to_ascii_lowercase();
    if lower.contains("image/png") {
      return Some("image/png");
    }
    if lower.contains("image/jpeg") || lower.contains("image/jpg") {
      return Some("image/jpeg");
    }
    if lower.contains("image/webp") {
      return Some("image/webp");
    }
    if lower.contains("image/svg+xml") {
      return Some("image/svg+xml");
    }
  }
  if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
    return Some("image/png");
  }
  if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
    return Some("image/jpeg");
  }
  if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
    return Some("image/webp");
  }
  None
}

async fn fetch_qr_image_data_url(
  client: &reqwest::Client,
  raw_url: Option<String>,
) -> Option<String> {
  let qr_url_raw = raw_url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())?;
  let qr_url = Url::parse(&qr_url_raw).ok()?;
  if qr_url.scheme() != "https" {
    return None;
  }
  let img_resp = client.get(qr_url).send().await.ok()?;
  if !img_resp.status().is_success() {
    return None;
  }
  let ct = img_resp
    .headers()
    .get(reqwest::header::CONTENT_TYPE)
    .and_then(|v| v.to_str().ok())
    .map(|s| s.to_string());
  let bytes = img_resp.bytes().await.ok()?;
  if bytes.is_empty() || bytes.len() > MAX_QR_IMAGE_BYTES {
    return None;
  }
  let mime = detect_qr_mime(ct.as_deref(), &bytes)?;
  use base64::Engine as _;
  let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
  Some(format!("data:{mime};base64,{encoded}"))
}

async fn load_remote_community_qr() -> Result<CommunityQrInfo, String> {
  let config_url = std::env::var("SUPRLOGS_COMMUNITY_CONFIG_URL")
    .ok()
    .map(|v| v.trim().to_string())
    .filter(|v| !v.is_empty())
    .unwrap_or_else(|| COMMUNITY_QR_JSON_URL.to_string());
  if config_url.trim().is_empty() {
    return Ok(fallback_community_qr());
  }
  let parsed = Url::parse(&config_url).map_err(|_| "无效的交流群配置地址".to_string())?;
  if parsed.scheme() != "https" {
    return Err("仅支持 HTTPS 远程配置".to_string());
  }

  let client = build_http_client(&format!("suprlogs/{}", env!("CARGO_PKG_VERSION")), 5)?;
  let resp = client
    .get(parsed)
    .send()
    .await
    .map_err(|e| format!("拉取交流群配置失败: {e}"))?;
  if !resp.status().is_success() {
    return Err(format!("拉取交流群配置返回 {}", resp.status()));
  }
  let cfg = resp
    .json::<RemoteCommunityConfig>()
    .await
    .map_err(|e| format!("解析交流群配置失败: {e}"))?;

  let mut info = fallback_community_qr();
  if let Some(v) = cfg.title.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
    info.title = v;
  }
  if let Some(v) = cfg.subtitle.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
    info.subtitle = v;
  }
  if let Some(v) = cfg.wechat_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
    info.wechat_id = v;
  }
  if let Some(v) = cfg
    .telegram_url
    .map(|s| s.trim().to_string())
    .filter(|s| Url::parse(s).is_ok_and(|u| u.scheme() == "https"))
  {
    info.telegram_url = v;
  }
  if let Some(v) = cfg.group_tip.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
    info.group_tip = v;
  }
  if let Some(v) = cfg
    .github_url
    .map(|s| s.trim().to_string())
    .filter(|s| Url::parse(s).is_ok_and(|u| u.scheme() == "https"))
  {
    info.github_url = v;
  }
  info.updated_at = cfg.updated_at.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

  info.qr_data_url = fetch_qr_image_data_url(&client, cfg.qr_url).await;
  info.wechat_qr_data_url = fetch_qr_image_data_url(&client, cfg.wechat_qr_url).await;
  info.source = "remote".to_string();
  Ok(info)
}

pub async fn fetch_community_qr(force: bool) -> Result<CommunityQrInfo, String> {
  let cache_lock = COMMUNITY_QR_CACHE
    .get_or_init(|| async { tokio::sync::Mutex::new(None) })
    .await;
  if !force {
    let guard = cache_lock.lock().await;
    if let Some((fetched_at, ref cached)) = *guard {
      if fetched_at.elapsed() < std::time::Duration::from_secs(600) {
        return Ok(cached.clone());
      }
    }
  }

  let info = match load_remote_community_qr().await {
    Ok(remote) => remote,
    Err(_) => fallback_community_qr(),
  };
  let mut guard = cache_lock.lock().await;
  *guard = Some((std::time::Instant::now(), info.clone()));
  Ok(info)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn asset(name: &str) -> GithubAsset {
    GithubAsset {
      name: name.to_string(),
      browser_download_url: format!("https://github.com/suprlearning/suprlogs/releases/download/v0.8.7/{name}"),
      size: 1,
      digest: None,
    }
  }

  fn release_assets() -> Vec<GithubAsset> {
    // Urutan asset dari GitHub API tidak dijamin; arm64 bisa muncul duluan.
    vec![
      asset("suprlogs-android-arm64-release.apk"),
      asset("suprlogs-android-universal-release.apk"),
      asset("suprlogs-windows-x64-setup.exe"),
    ]
  }

  #[test]
  fn android_arm64_device_gets_arm64_split() {
    let assets = release_assets();
    let picked = select_android_asset(&assets, "aarch64").expect("asset android");
    assert_eq!(picked.name, "suprlogs-android-arm64-release.apk");
  }

  #[test]
  fn android_32bit_and_unknown_arch_get_universal() {
    let assets = release_assets();
    for arch in ["arm", "x86", "x86_64", "riscv64", ""] {
      let picked = select_android_asset(&assets, arch).expect("asset android");
      assert_eq!(
        picked.name, "suprlogs-android-universal-release.apk",
        "arch {arch}"
      );
    }
  }

  #[test]
  fn android_arm64_falls_back_to_universal_without_split() {
    let assets = vec![asset("suprlogs-android-universal-release.apk")];
    let picked = select_android_asset(&assets, "aarch64").expect("asset android");
    assert_eq!(picked.name, "suprlogs-android-universal-release.apk");
  }

  #[test]
  fn android_asset_never_falls_back_to_arm64_only() {
    let assets = vec![asset("suprlogs-android-arm64-release.apk")];
    assert!(select_android_asset(&assets, "arm").is_none());
  }

  #[test]
  fn android_error_mapping_covers_reqwest_send_failure() {
    // Error persis dari keluhan 0.8.7->0.8.8 saat pindah aplikasi.
    let mapped = map_android_download_error(
      "error sending request for url (https://github.com/suprlearning/suprlogs/releases/download/v0.8.8/suprlogs-android-universal-release.apk)",
    );
    assert!(mapped.contains("Koneksi terputus"), "{mapped}");
  }

  #[test]
  fn android_error_mapping_is_indonesian() {
    let socket = map_android_download_error(
      "java.net.SocketException: Software caused connection abort",
    );
    assert!(socket.contains("Koneksi terputus"), "{socket}");
    let timeout = map_android_download_error("timeout: operation timed out");
    assert!(timeout.contains("kehabisan waktu"), "{timeout}");
    let dns = map_android_download_error("java.net.UnknownHostException: github.com");
    assert!(dns.contains("DNS"), "{dns}");
  }

  #[test]
  fn content_range_parsing() {
    assert_eq!(
      parse_content_range("bytes 100-199/500"),
      (Some(100), Some(500))
    );
    assert_eq!(parse_content_range("bytes 100-199/*"), (Some(100), None));
    assert_eq!(parse_content_range("nonsense"), (None, None));
  }
}
