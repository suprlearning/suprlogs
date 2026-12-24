//! Status engine sing-box mobile yang dipakai bersama modul Android VPN.
//!
//! Engine pool mobile dan VPN Android berjalan di proses yang sama, jadi
//! statusnya disimpan sebagai flag atomik global. Pemanggil yang memulai
//! atau menghentikan engine wajib memperbarui flag ini; pembaca cukup
//! memeriksa [`engine::mobile_singbox_running`].

pub mod engine {
  use std::sync::atomic::{AtomicBool, Ordering};

  static MOBILE_ENGINE_RUNNING: AtomicBool = AtomicBool::new(false);

  /// Tandai engine sing-box mobile sedang berjalan atau sudah berhenti.
  pub fn set_mobile_engine_running(running: bool) {
    MOBILE_ENGINE_RUNNING.store(running, Ordering::SeqCst);
  }

  /// `true` bila engine sing-box mobile terakhir ditandai sedang berjalan.
  pub fn mobile_singbox_running() -> bool {
    MOBILE_ENGINE_RUNNING.load(Ordering::SeqCst)
  }

  #[cfg(test)]
  mod tests {
    use super::*;

    #[test]
    fn mobile_engine_flag_round_trips() {
      set_mobile_engine_running(false);
      assert!(!mobile_singbox_running());
      set_mobile_engine_running(true);
      assert!(mobile_singbox_running());
      set_mobile_engine_running(false);
      assert!(!mobile_singbox_running());
    }
  }
}
