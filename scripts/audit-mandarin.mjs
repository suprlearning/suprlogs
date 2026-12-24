#!/usr/bin/env node
// Audit Mandarin (item 6): gerbang kelengkapan kamus i18n Suprlogs.
//
// Gagal (exit 1) bila:
//  - kunci literal t()/tHtml() di src/main.ts hilang dari kamus `indonesian`
//    (src/locales/id.ts) atau dari `english` (src/locales/en.ts);
//  - nilai terjemahan id/en (termasuk backendExactId) mengandung aksara Han;
//  - ada kunci duplikat di dalam satu kamus (JS diam-diam menimpa);
//  - label tahap grup dari group_*.rs tidak punya entri terjemahan id
//    (indonesian/backendExactId) atau pola di src/i18n.ts;
//  - frasa residual majemuk tidak ada di BACKEND_PHRASES_ID, atau simulasi
//    fallback frasa (terpanjang-dulu) masih menyisakan aksara Han.
//
// Panggilan t() non-literal (variabel/template berinterpolasi) tidak bisa
// diaudit statis: dihitung dan dilaporkan sebagai peringatan, bukan gagal.
//
// Jalankan: node scripts/audit-mandarin.mjs
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => fs.readFileSync(path.join(root, rel), "utf8");
const HAN = /[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]/;

const failures = [];
const warnings = [];
const fail = (msg) => failures.push(msg);

// --- Kamus: parse pasangan "kunci": "nilai" dari potongan export ---------
function parseDict(file, exportName, nextExportName) {
  const src = read(file);
  const start = src.indexOf(`export const ${exportName}`);
  if (start < 0) throw new Error(`${file}: export ${exportName} tidak ditemukan`);
  const end = nextExportName ? src.indexOf(`export const ${nextExportName}`, start) : src.length;
  const slice = src.slice(start, end < 0 ? src.length : end);
  const dict = new Map();
  const re = /"((?:\\.|[^"\\])*)"\s*:\s*"((?:\\.|[^"\\])*)"/g;
  let m;
  while ((m = re.exec(slice))) {
    const key = JSON.parse(`"${m[1]}"`);
    const value = JSON.parse(`"${m[2]}"`);
    if (dict.has(key)) fail(`${file} (${exportName}): kunci duplikat ${JSON.stringify(key)}`);
    dict.set(key, value);
  }
  return dict;
}

const indonesian = parseDict("src/locales/id.ts", "indonesian", "backendExactId");
const backendExactId = parseDict("src/locales/id.ts", "backendExactId", null);
const english = parseDict("src/locales/en.ts", "english", null);

for (const [name, dict] of [
  ["indonesian", indonesian],
  ["backendExactId", backendExactId],
  ["english", english],
]) {
  for (const [key, value] of dict) {
    if (HAN.test(value)) {
      fail(`nilai ${name} mengandung Han: ${JSON.stringify(key)} => ${JSON.stringify(value)}`);
    }
  }
}

// --- Kunci t()/tHtml() literal di src/main.ts ----------------------------
function readStringLiteral(src, i) {
  const quote = src[i];
  let out = "";
  i += 1;
  while (i < src.length) {
    const c = src[i];
    if (c === "\\") {
      const n = src[i + 1];
      if (n === "n") out += "\n";
      else if (n === "t") out += "\t";
      else if (n === "r") out += "\r";
      else if (n === "u" && src[i + 2] === "{") {
        const close = src.indexOf("}", i);
        out += String.fromCodePoint(parseInt(src.slice(i + 3, close), 16));
        i = close + 1;
        continue;
      } else if (n === "u") {
        out += String.fromCharCode(parseInt(src.slice(i + 2, i + 6), 16));
        i += 6;
        continue;
      } else out += n;
      i += 2;
      continue;
    }
    if (quote === "`" && c === "$" && src[i + 1] === "{") return null; // dinamis
    if (c === quote) return { value: out, end: i + 1 };
    out += c;
    i += 1;
  }
  return null;
}

const main = read("src/main.ts");
const keys = new Map(); // kunci -> baris pertama
let dynamicCalls = 0;
const callRe = /(?<![\w$.])(tHtml|t)\s*\(/g;
let match;
while ((match = callRe.exec(main))) {
  let i = callRe.lastIndex;
  while (i < main.length && /\s/.test(main[i])) i += 1;
  const c = main[i];
  const literal = c === '"' || c === "'" || c === "`" ? readStringLiteral(main, i) : null;
  if (literal) {
    if (!keys.has(literal.value)) {
      keys.set(literal.value, main.slice(0, match.index).split("\n").length);
    }
  } else {
    dynamicCalls += 1;
  }
}
if (dynamicCalls > 0) {
  warnings.push(`${dynamicCalls} panggilan t()/tHtml() non-literal tidak ter-audit statis`);
}

let missingId = 0;
let missingEn = 0;
for (const [key, line] of keys) {
  if (!indonesian.has(key)) {
    missingId += 1;
    fail(`kunci t() hilang dari indonesian (main.ts:${line}): ${JSON.stringify(key)}`);
  }
  if (!english.has(key)) {
    missingEn += 1;
    fail(`kunci t() hilang dari english (main.ts:${line}): ${JSON.stringify(key)}`);
  }
}

// --- Label tahap grup dari Rust -------------------------------------------
const i18n = read("src/i18n.ts");
const stageLabels = new Set();
for (const file of [
  "src-tauri/src/session_manager/group_chat.rs",
  "src-tauri/src/session_manager/group_execution.rs",
]) {
  const src = read(file);
  const add = (raw) => stageLabels.add(raw.replace(/\{[^}]*\}/g, "{n}"));
  let m;
  // stage_label = format!("...") / stage_label: Some(format!("...")) /
  // message.stage_label = Some(format!("..."))
  const assignRe = /stage_label\s*[:=]\s*(?:Some\()?format!\("([^"]+)"/g;
  while ((m = assignRe.exec(src))) add(m[1]);
  // let stage_label = if ... { Some("...".to_string()) } else { ... }
  const blockRe = /let stage_label = if[\s\S]{0,600}?\n\s*\} else \{[\s\S]{0,200}?\n\s*\};/;
  const block = src.match(blockRe);
  if (block) {
    const someRe = /Some\("([^"]+)"\.to_string\(\)\)/g;
    while ((m = someRe.exec(block[0]))) add(m[1]);
  }
  // matches!(stage_label, Some("a" | "b" | "c")) dan perbandingan label.
  const matchRe = /matches!\(stage_label, Some\(([^)]*)\)\)/g;
  while ((m = matchRe.exec(src))) {
    const quotedRe = /"([^"]+)"/g;
    let q;
    while ((q = quotedRe.exec(m[1]))) add(q[1]);
  }
  const cmpRe = /stage_label\s*(?:==|!=)\s*Some\("([^"]+)"\)/g;
  while ((m = cmpRe.exec(src))) add(m[1]);
}
for (const label of stageLabels) {
  // Kepala label sebelum placeholder/pemisah: harus ada sebagai entri kamus
  // persis, atau muncul di i18n.ts sebagai pola regex/frasa backend.
  const head = label.split(/[·#{]/)[0].trim();
  const covered =
    indonesian.has(label) || backendExactId.has(label) || i18n.includes(head);
  if (!covered) fail(`label tahap grup tanpa terjemahan id: ${JSON.stringify(label)}`);
}

// --- Frasa residual + simulasi fallback ------------------------------------
const RESIDUAL = [
  "步骤", "后台", "终端命令", "双击", "失效", "新增", "合并", "登录态",
  "重定向", "远程", "电脑", "文件操作", "等待确认", "综合定稿",
  "方案初稿", "交叉评审",
];
function parsePhrases(blockName, nextBlockName) {
  const start = i18n.indexOf(`const ${blockName}`);
  const end = nextBlockName ? i18n.indexOf(`const ${nextBlockName}`, start) : i18n.length;
  const slice = i18n.slice(start, end < 0 ? i18n.length : end);
  const pairs = [];
  const re = /\["((?:\\.|[^"\\])*)",\s*"((?:\\.|[^"\\])*)"\]/g;
  let m;
  while ((m = re.exec(slice))) pairs.push([JSON.parse(`"${m[1]}"`), JSON.parse(`"${m[2]}"`)]);
  return pairs;
}
const phrasesId = parsePhrases("BACKEND_PHRASES_ID", "BACKEND_PHRASES_EN");
const phraseKeysId = new Set(phrasesId.map(([zh]) => zh));
for (const phrase of RESIDUAL) {
  if (!phraseKeysId.has(phrase)) fail(`frasa residual hilang dari BACKEND_PHRASES_ID: ${phrase}`);
}
if (!/BACKEND_PHRASES_ID_SORTED/.test(i18n) || !/b\[0\]\.length - a\[0\]\.length/.test(i18n)) {
  fail("translateBackendFallback tidak lagi mengurutkan frasa terpanjang-dulu");
}
// Simulasi persis fallback: urut terpanjang-dulu (stabil), split/join.
function simulateFallback(source, pairs) {
  const sorted = [...pairs].sort((a, b) => b[0].length - a[0].length);
  let out = source;
  for (const [zh, translated] of sorted) {
    if (out.includes(zh)) out = out.split(zh).join(translated);
  }
  return out.replace(/\s+/g, " ").trim();
}
const sample = RESIDUAL.join("、") + "，群聊笔记本第3步已失效";
const simulated = simulateFallback(sample, phrasesId);
if (HAN.test(simulated)) {
  fail(`simulasi fallback frasa masih menyisakan Han: ${JSON.stringify(simulated)}`);
}

// --- Laporan ----------------------------------------------------------------
console.log(
  `audit-mandarin: ${keys.size} kunci t()/tHtml() literal, ` +
    `indonesian ${indonesian.size}, backendExactId ${backendExactId.size}, english ${english.size}, ` +
    `label tahap grup ${stageLabels.size} (${[...stageLabels].join(", ")})`,
);
console.log(`simulasi fallback: ${JSON.stringify(sample)} -> ${JSON.stringify(simulated)}`);
for (const warning of warnings) console.log(`PERINGATAN: ${warning}`);
if (failures.length > 0) {
  console.error(`\nGAGAL (${failures.length}):`);
  for (const failure of failures) console.error(`- ${failure}`);
  process.exit(1);
}
console.log("LULUS: tidak ada kunci hilang, nilai Han, atau label tahap tanpa terjemahan.");
