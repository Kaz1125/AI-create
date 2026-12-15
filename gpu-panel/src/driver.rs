//! Driver list, download, verification and installation (v2.0).
//!
//! Driver list: NVIDIA's AjaxDriverService (DriverManualLookup). This endpoint is not
//! documented by NVIDIA; it is the one used by open-source tools such as
//! TinyNvidiaUpdateChecker. GPU name -> pfid and OS -> osID tables come from
//! https://github.com/ZenitH-AT/nvidia-data (data scraped from NVIDIA's lookupValueSearch).

#![cfg_attr(not(windows), allow(dead_code))]

use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

const AJAX_URL: &str =
    "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup";
const GPU_DATA_URL: &str = "https://raw.githubusercontent.com/ZenitH-AT/nvidia-data/main/gpu-data.json";
const OS_DATA_URL: &str = "https://raw.githubusercontent.com/ZenitH-AT/nvidia-data/main/os-data.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    GameReady,
    Studio,
    Notebook,
    StudioNotebook,
    Enterprise,
    Other,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::GameReady => "Game Ready",
            Kind::Studio => "Studio",
            Kind::Notebook => "Game Ready (ノートPC)",
            Kind::StudioNotebook => "Studio (ノートPC)",
            Kind::Enterprise => "RTX Enterprise",
            Kind::Other => "その他",
        }
    }
    pub fn is_studio(self) -> bool {
        matches!(self, Kind::Studio | Kind::StudioNotebook)
    }
}

#[derive(Clone, Debug)]
pub struct DriverEntry {
    pub version: String,
    pub name: String,
    pub kind: Kind,
    pub date: String,
    pub size: String,
    pub url: String,
    pub pdf: Option<String>,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub gpu: String,
    pub pfid: u32,
    pub os_id: u32,
    pub os_name: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout_read(std::time::Duration::from_secs(60))
        .user_agent("GPU-Panel")
        .build()
}

fn get_json(url: &str) -> Result<Value, String> {
    let resp = agent().get(url).call().map_err(|e| format!("通信に失敗しました ({url}): {e}"))?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("応答を解析できません: {e}"))
}

fn cache_path(name: &str) -> PathBuf {
    crate::sys::data_dir().join("cache").join(name)
}

/// Fetches a metadata file, falling back to the last cached copy when offline.
fn get_metadata(url: &str, name: &str) -> Result<Value, String> {
    match get_json(url) {
        Ok(v) => {
            let p = cache_path(name);
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::write(&p, v.to_string());
            Ok(v)
        }
        Err(e) => std::fs::read_to_string(cache_path(name))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .ok_or(e),
    }
}

fn as_u32(v: &Value) -> Option<u32> {
    v.as_u64().map(|n| n as u32).or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// Normalises an NVAPI GPU name ("NVIDIA GeForce RTX 5080") to the table key ("GeForce RTX 5080").
pub fn table_name(gpu: &str) -> (String, bool) {
    let mut n = gpu.trim().trim_start_matches("NVIDIA").trim().to_string();
    let notebook = n.contains("Laptop GPU");
    n = n.replace("Laptop GPU", "").trim().to_string();
    (n, notebook)
}

pub fn resolve_target(gpu_name: &str, win_build: u32) -> Result<Target, String> {
    let gpus = get_metadata(GPU_DATA_URL, "gpu-data.json")?;
    let oses = get_metadata(OS_DATA_URL, "os-data.json")?;
    let (key, notebook) = table_name(gpu_name);
    let order: [&str; 2] = if notebook { ["notebook", "desktop"] } else { ["desktop", "notebook"] };
    let pfid = order
        .iter()
        .find_map(|sec| gpus.get(*sec).and_then(|m| m.get(&key)).and_then(as_u32))
        .ok_or_else(|| format!("GPU「{key}」が対応表に見つかりません(対応表が古い可能性があります)"))?;
    let want = if win_build >= 22000 { "Windows 11" } else { "Windows 10 64-bit" };
    let os = oses
        .as_array()
        .and_then(|a| a.iter().find(|o| o.get("name").and_then(|n| n.as_str()) == Some(want)))
        .ok_or_else(|| format!("OS「{want}」が対応表に見つかりません"))?;
    Ok(Target {
        gpu: key,
        pfid,
        os_id: os.get("id").and_then(as_u32).ok_or("OS ID が不正です")?,
        os_name: want.to_string(),
    })
}

fn pct_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s).decode_utf8_lossy().replace('+', " ")
}

fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag.trim_start_matches('/').split_whitespace().next().unwrap_or("").to_lowercase();
                if matches!(t.as_str(), "br" | "p" | "li" | "div" | "tr" | "h1" | "h2" | "h3" | "h4") {
                    out.push('\n');
                }
                if t == "li" && !tag.starts_with('/') {
                    out.push_str("・");
                }
            }
            _ if in_tag => tag.push(c),
            _ => out.push(c),
        }
    }
    let out = out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    let mut lines: Vec<&str> = out.lines().map(|l| l.trim()).collect();
    lines.dedup_by(|a, b| a.is_empty() && b.is_empty());
    lines.join("\n").trim().to_string()
}

fn first_pdf(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let mut idx = 0;
    while let Some(p) = lower[idx..].find("href=") {
        let start = idx + p + 5;
        let rest = &html[start..];
        let quote = rest.chars().next()?;
        let body = if quote == '"' || quote == '\'' { &rest[1..] } else { rest };
        let end = body.find(|c: char| c == '"' || c == '\'' || c == ' ' || c == '>').unwrap_or(body.len());
        let url = &body[..end];
        if url.to_lowercase().ends_with(".pdf") {
            return Some(url.to_string());
        }
        idx = start;
    }
    None
}

pub fn classify(url: &str, feature_preview: bool) -> Kind {
    let path = pct_decode(url).to_lowercase();
    if path.contains("/quadro_certified/") {
        let _ = feature_preview;
        return Kind::Enterprise;
    }
    let file = path.rsplit('/').next().unwrap_or("");
    let parts: Vec<&str> = file.trim_end_matches(".exe").split('-').collect();
    let notebook = parts.contains(&"notebook");
    if parts.contains(&"nsd") {
        return if notebook { Kind::StudioNotebook } else { Kind::Studio };
    }
    if notebook {
        return Kind::Notebook;
    }
    if parts.contains(&"desktop") {
        return Kind::GameReady;
    }
    Kind::Other
}

pub fn fetch_list(t: &Target, count: u32) -> Result<Vec<DriverEntry>, String> {
    let url = format!("{AJAX_URL}&pfid={}&osID={}&dch=1&numberOfResults={count}&languageCode=1078", t.pfid, t.os_id);
    let v = get_json(&url)?;
    parse_list(&v, t)
}

pub fn parse_list(v: &Value, t: &Target) -> Result<Vec<DriverEntry>, String> {
    let ok = v.get("Success").and_then(as_u32).unwrap_or(0);
    let ids = v.get("IDS").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if ok == 0 || ids.is_empty() {
        let p = crate::sys::data_dir().join("cache").join("last-driver-response.json");
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(&p, v.to_string());
        return Err(format!("この GPU / OS 向けのドライバが見つかりませんでした(pfid={}, osID={})", t.pfid, t.os_id));
    }
    let s = |d: &Value, k: &str| d.get(k).map(|x| x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string())).unwrap_or_default();
    let mut out = Vec::new();
    for item in ids {
        let Some(d) = item.get("downloadInfo") else { continue };
        let url = pct_decode(&s(d, "DownloadURL"));
        let fp = s(d, "IsFeaturePreview") == "1";
        let other = pct_decode(&s(d, "OtherNotes"));
        out.push(DriverEntry {
            version: s(d, "Version"),
            name: pct_decode(&s(d, "Name")),
            kind: classify(&url, fp),
            date: s(d, "ReleaseDateTime"),
            size: s(d, "DownloadURLFileSize"),
            pdf: first_pdf(&other),
            notes: html_to_text(&pct_decode(&s(d, "ReleaseNotes"))),
            url,
        });
    }
    Ok(out)
}

/// Version string "621.47" -> comparable number 62147.
pub fn version_key(v: &str) -> u32 {
    let mut it = v.trim().split('.');
    let major: u32 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let minor: u32 = it.next().and_then(|x| x.get(..2.min(x.len())).and_then(|y| y.parse().ok())).unwrap_or(0);
    major * 100 + minor
}

// ---------------------------------------------------------------- jobs

#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

pub fn download_dir() -> PathBuf {
    crate::sys::data_dir().join("downloads")
}

pub fn download(url: &str, dest: &Path, prog: &Arc<Progress>) -> Result<(), String> {
    if !url.starts_with("https://") || !url.contains(".nvidia.com/") {
        return Err(format!("NVIDIA 以外の URL はダウンロードしません: {url}"));
    }
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    let resp = agent().get(url).call().map_err(|e| format!("ダウンロードに失敗しました: {e}"))?;
    let total: u64 = resp.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    prog.total.store(total, Ordering::Relaxed);
    prog.done.store(0, Ordering::Relaxed);
    let part = dest.with_extension("part");
    let mut f = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut r = resp.into_reader();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        if prog.cancel.load(Ordering::Relaxed) {
            drop(f);
            let _ = std::fs::remove_file(&part);
            return Err("キャンセルしました".into());
        }
        let n = r.read(&mut buf).map_err(|e| format!("ダウンロード中に切断されました: {e}"))?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        prog.done.fetch_add(n as u64, Ordering::Relaxed);
    }
    drop(f);
    if total > 0 && prog.done.load(Ordering::Relaxed) != total {
        let _ = std::fs::remove_file(&part);
        return Err("ダウンロードしたサイズが一致しません".into());
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// Runs a hidden PowerShell command and returns stdout.
pub fn powershell(script: &str) -> Result<String, String> {
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| format!("PowerShell を起動できません: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(format!("{} {}", stdout, String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn ps_quote(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', "''"))
}

#[cfg(windows)]
fn hide_window(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
fn hide_window(_: &mut std::process::Command) {}

/// Checks the Authenticode signature is valid and issued to NVIDIA Corporation.
pub fn verify_signature(path: &Path) -> Result<String, String> {
    let script = format!(
        "$s = Get-AuthenticodeSignature -LiteralPath {}; \"$($s.Status)|$($s.SignerCertificate.Subject)\"",
        ps_quote(path)
    );
    let out = powershell(&script)?;
    let (status, subject) = out.split_once('|').unwrap_or((&out, ""));
    if status.trim() != "Valid" {
        return Err(format!("デジタル署名が有効ではありません(状態: {status})"));
    }
    if !subject.contains("O=NVIDIA Corporation") && !subject.contains("CN=NVIDIA Corporation") {
        return Err(format!("署名者が NVIDIA ではありません: {subject}"));
    }
    Ok(subject.to_string())
}

pub fn create_restore_point(desc: &str) -> Result<(), String> {
    let script = format!(
        "Checkpoint-Computer -Description '{}' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop",
        desc.replace('\'', "''")
    );
    powershell(&script).map(|_| ())
}

pub fn find_7zip() -> Option<PathBuf> {
    let mut cands = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Ok(p) = std::env::var(var) {
            cands.push(PathBuf::from(&p).join("7-Zip").join("7z.exe"));
            cands.push(PathBuf::from(&p).join("NanaZip").join("NanaZipC.exe"));
        }
    }
    cands.into_iter().find(|p| p.exists())
}

/// Components that the light install keeps (besides the installer core).
pub const CORE_KEEP: &[&str] = &["Display.Driver", "NVI2", "EULA.txt", "license.txt", "ListDevices.txt", "setup.cfg", "setup.exe"];

/// Extracts the package with 7-Zip and removes every component not in `keep`.
/// Returns the path of setup.exe to run.
pub fn prepare_light(exe: &Path, extra_keep: &[&str]) -> Result<PathBuf, String> {
    let seven = find_7zip().ok_or("7-Zip が見つかりません(軽量インストールには 7-Zip が必要です)")?;
    let dir = exe.with_extension("light");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("古い展開フォルダを消せません: {e}"))?;
    }
    let mut cmd = std::process::Command::new(&seven);
    cmd.arg("x").arg("-y").arg(format!("-o{}", dir.display())).arg(exe);
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| format!("7-Zip を起動できません: {e}"))?;
    if !out.status.success() || !dir.join("setup.exe").exists() || !dir.join("setup.cfg").exists() {
        return Err(format!("展開に失敗しました: {}", String::from_utf8_lossy(&out.stderr)));
    }
    if !dir.join("Display.Driver").exists() {
        return Err("展開結果に Display.Driver がありません。パッケージ構成が想定と違うため中止しました。".into());
    }
    for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if CORE_KEEP.contains(&name.as_str()) || extra_keep.contains(&name.as_str()) {
            continue;
        }
        let p = entry.path();
        let r = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        r.map_err(|e| format!("{name} を削除できません: {e}"))?;
    }
    // setup.cfg references EULA / privacy files that are no longer present; drop those lines.
    let cfg = dir.join("setup.cfg");
    let text = std::fs::read_to_string(&cfg).map_err(|e| e.to_string())?;
    let filtered: Vec<&str> = text
        .lines()
        .filter(|l| !(l.contains("${{EulaHtmlFile}}") || l.contains("${{FunctionalConsentFile}}") || l.contains("${{PrivacyPolicyFile}}")))
        .collect();
    std::fs::write(&cfg, filtered.join("\r\n")).map_err(|e| e.to_string())?;
    Ok(dir.join("setup.exe"))
}

/// Runs the NVIDIA installer silently and waits. Returns the exit code.
pub fn run_installer(setup: &Path, clean: bool) -> Result<i32, String> {
    let mut cmd = std::process::Command::new(setup);
    cmd.args(["-s", "-noreboot", "-noeula"]);
    if clean {
        cmd.arg("-clean");
    }
    if let Some(d) = setup.parent() {
        cmd.current_dir(d);
    }
    let status = cmd.status().map_err(|e| format!("インストーラを起動できません: {e}"))?;
    Ok(status.code().unwrap_or(-1))
}

// ---------------------------------------------------------------- Windows Update

const WU_KEY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";

fn reg(args: &[&str]) -> Result<String, String> {
    let mut cmd = std::process::Command::new("reg.exe");
    cmd.args(args);
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() { Ok(s) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// True when the "Do not include drivers with Windows Updates" policy is set.
pub fn wu_driver_block() -> bool {
    reg(&["query", WU_KEY, "/v", "ExcludeWUDriversInQualityUpdate"])
        .map(|s| s.contains("0x1"))
        .unwrap_or(false)
}

pub fn set_wu_driver_block(on: bool) -> Result<(), String> {
    if on {
        reg(&["add", WU_KEY, "/v", "ExcludeWUDriversInQualityUpdate", "/t", "REG_DWORD", "/d", "1", "/f"]).map(|_| ())
    } else {
        reg(&["delete", WU_KEY, "/v", "ExcludeWUDriversInQualityUpdate", "/f"]).map(|_| ())
    }
}

#[cfg(windows)]
pub fn windows_build() -> u32 {
    reg(&["query", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "/v", "CurrentBuildNumber"])
        .ok()
        .and_then(|s| s.split_whitespace().last().and_then(|x| x.parse().ok()))
        .unwrap_or(22000)
}
#[cfg(not(windows))]
pub fn windows_build() -> u32 {
    26100
}

// ------------------------------------------------------------------ recommendation

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Stable,
    Latest,
    Creator,
}

impl Purpose {
    pub fn label(self) -> &'static str {
        match self {
            Purpose::Stable => "安定重視",
            Purpose::Latest => "最新・新作ゲーム重視",
            Purpose::Creator => "クリエイター(Studio)",
        }
    }
}

/// Whether a reason is a plain fact (dates, type) or an inference drawn from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    Fact,
    Inference,
    Source,
}

#[derive(Clone, Debug)]
pub struct Reco {
    pub index: usize,
    pub score: i32,
    pub reasons: Vec<(Basis, String)>,
}

/// Parses the release date in any of the shapes NVIDIA uses, e.g. "2026 December 1"
/// (seen on the live API, 2026-12), "Tue Dec 01, 2026" or "2026-12-01".
pub fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let tokens: Vec<String> = s
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let month_name = tokens
        .iter()
        .find_map(|t| (t.len() >= 3 && t.chars().all(|c| c.is_ascii_alphabetic())).then(|| MONTHS.iter().position(|m| t.starts_with(m))).flatten());
    let nums: Vec<u32> = tokens.iter().filter_map(|t| t.parse().ok()).collect();
    let year = *nums.iter().find(|n| **n >= 1990)?;
    let rest: Vec<u32> = nums.iter().copied().filter(|n| *n < 1990).collect();
    let (month, day) = match month_name {
        Some(m) => (m as u32 + 1, *rest.first()?),
        None => (*rest.first()?, *rest.get(1)?),
    };
    chrono::NaiveDate::from_ymd_opt(year as i32, month, day)
}

/// Scores drivers for a purpose. Only release dates and driver type are used, because no
/// public per-GPU, per-driver performance or crash data exists to draw on.
pub fn recommend(list: &[DriverEntry], purpose: Purpose, current: &str, today: chrono::NaiveDate) -> Vec<Reco> {
    use Basis::*;
    let cur = version_key(current);
    let mut out = Vec::new();
    for (i, e) in list.iter().enumerate() {
        let studio = e.kind.is_studio();
        match purpose {
            Purpose::Latest if studio => continue,
            Purpose::Creator if !studio => continue,
            _ => {}
        }
        if matches!(e.kind, Kind::Other | Kind::Enterprise) {
            continue;
        }
        let Some(date) = parse_date(&e.date) else { continue };
        let age = (today - date).num_days();
        // Next newer release of the same family (Game Ready vs Studio).
        let next = list
            .iter()
            .filter(|o| o.kind.is_studio() == studio && version_key(&o.version) > version_key(&e.version))
            .filter_map(|o| parse_date(&o.date))
            .min();
        let gap = next.map(|n| (n - date).num_days());
        let newer_count = list
            .iter()
            .filter(|o| o.kind.is_studio() == studio && version_key(&o.version) > version_key(&e.version))
            .count();

        let mut score = 50;
        let mut why = vec![(Fact, format!("{} / 公開 {}(公開から {age} 日)", e.kind.label(), date.format("%Y-%m-%d")))];
        match purpose {
            Purpose::Latest => {
                score = 100 - 12 * newer_count as i32;
                if newer_count == 0 {
                    why.push((Fact, "この GPU 向けで最も新しい Game Ready ドライバです。".into()));
                    why.push((Source, "NVIDIA は新作ゲーム向けの最適化を Game Ready ドライバで配布すると説明しています。".into()));
                } else {
                    why.push((Fact, format!("これより新しい Game Ready が {newer_count} 件あります。")));
                }
                if age < 3 {
                    score -= 5;
                    why.push((Inference, "公開直後のため、不具合報告はまだ少ない段階です。".into()));
                }
            }
            Purpose::Stable | Purpose::Creator => {
                if age < 14 {
                    score -= 25;
                    why.push((Inference, "公開から 2 週間未満。利用者の不具合報告が出揃っていない可能性があります。".into()));
                } else if age <= 120 {
                    score += 15;
                    why.push((Inference, "公開から 2 週間〜4 か月。評判が出揃い、かつ新しめの期間です。".into()));
                } else if age > 240 {
                    score -= 20;
                    why.push((Inference, "8 か月以上前の版。新しいゲームへの対応やセキュリティ修正が入っていない可能性があります。".into()));
                }
                if studio {
                    score += if purpose == Purpose::Creator { 20 } else { 10 };
                    why.push((Source, "Studio ドライバは主要クリエイティブアプリで長めにテストされ、長期安定性を重視すると NVIDIA が説明しています。".into()));
                }
                if purpose == Purpose::Creator && newer_count == 0 && age >= 7 {
                    score += 10;
                    why.push((Fact, "最新の Studio ドライバです。".into()));
                }
            }
        }
        match gap {
            Some(g) if g <= 10 => {
                score -= 20;
                why.push((Fact, format!("{g} 日後に次の版が出ています。")));
                why.push((Inference, "短期間で差し替えられた版は、不具合修正のための更新だった可能性があります。".into()));
            }
            Some(g) if g >= 21 && purpose != Purpose::Latest => {
                score += 5;
                why.push((Fact, format!("次の版まで {g} 日あり、急ぎの差し替えはありません。")));
            }
            _ => {}
        }
        if version_key(&e.version) == cur {
            why.push((Fact, "現在インストールされている版です。問題が出ていなければ変更は不要です。".into()));
        }
        out.push(Reco { index: i, score, reasons: why });
    }
    out.sort_by(|a, b| b.score.cmp(&a.score).then(version_key(&list[b.index].version).cmp(&version_key(&list[a.index].version))));
    out
}

/// True when the release notes / name mention the query (e.g. a game title).
pub fn matches_query(e: &DriverEntry, q: &str) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty()
        || e.version.contains(&q)
        || e.name.to_lowercase().contains(&q)
        || e.notes.to_lowercase().contains(&q)
}

/// Sample data for non-Windows preview builds and tests.
#[cfg(any(test, not(windows)))]
pub fn mock_list() -> Vec<DriverEntry> {
    let mk = |v: &str, k: Kind, d: &str| DriverEntry {
        version: v.into(),
        name: format!("{} Driver", k.label()),
        kind: k,
        date: d.into(),
        size: "905.12 MB".into(),
        url: format!("https://international.download.nvidia.com/Windows/{v}/{v}-desktop-win10-win11-64bit-international-dch-whql.exe"),
        pdf: Some(format!("https://us.download.nvidia.com/Windows/{v}/{v}-win11-win10-release-notes.pdf")),
        notes: format!(
            "Game Ready for {}\n・不具合修正: 一部ゲームでのクラッシュ\n・既知の問題: 特定のモニターでちらつき",
            match v { "621.47" => "Skyline Racers 2", "621.24" => "Frost Hollow", "621.01" => "Iron Tide", "616.92" => "Starfall Odyssey", _ => "新作ゲーム" }
        ),
    };
    vec![
        mk("621.47", Kind::GameReady, "2026 December 1"),
        mk("621.24", Kind::GameReady, "2026 November 12"),
        mk("621.20", Kind::Studio, "2026 November 10"),
        mk("621.01", Kind::GameReady, "2026 October 27"),
        mk("616.92", Kind::GameReady, "2026 September 22"),
        mk("616.80", Kind::Studio, "2026 September 15"),
        mk("610.88", Kind::GameReady, "2026 July 28"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_urls() {
        assert_eq!(classify("https://international.download.nvidia.com/Windows/621.47/621.47-desktop-win10-win11-64bit-international-dch-whql.exe", false), Kind::GameReady);
        assert_eq!(classify("https://international.download.nvidia.com/Windows/621.20/621.20-desktop-win10-win11-64bit-international-nsd-dch-whql.exe", false), Kind::Studio);
        assert_eq!(classify("https://international.download.nvidia.com/Windows/621.47/621.47-notebook-win10-win11-64bit-international-dch-whql.exe", false), Kind::Notebook);
        assert_eq!(classify("https://international.download.nvidia.com/Windows/Quadro_Certified/600.1/x.exe", false), Kind::Enterprise);
    }

    #[test]
    fn recommend_stable() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let l = mock_list();
        let r = recommend(&l, Purpose::Stable, "621.47", today);
        // 621.47 is 14 days old; 621.24 was replaced 2 weeks later; 616.92 replaced after 35 days.
        assert!(!r.is_empty());
        let latest = recommend(&l, Purpose::Latest, "621.47", today);
        assert_eq!(l[latest[0].index].version, "621.47");
        let cr = recommend(&l, Purpose::Creator, "621.47", today);
        assert!(l[cr[0].index].kind.is_studio());
        let d = chrono::NaiveDate::from_ymd_opt(2026, 12, 1);
        assert_eq!(parse_date("Tue Dec 01, 2026"), d);
        assert_eq!(parse_date("2026 December 1"), d);
        assert_eq!(parse_date("2026-12-01"), d);
        assert_eq!(parse_date("December 1, 2026"), d);
        assert_eq!(parse_date("2026 September 22"), chrono::NaiveDate::from_ymd_opt(2026, 9, 22));
        assert_eq!(parse_date(""), None);
    }

    #[test]
    fn versions() {
        assert!(version_key("621.47") > version_key("621.24"));
        assert_eq!(version_key("596.49"), 59649);
        assert_eq!(table_name("NVIDIA GeForce RTX 4070 Laptop GPU"), ("GeForce RTX 4070".to_string(), true));
    }

    #[test]
    fn parse_sample() {
        let t = Target { gpu: "x".into(), pfid: 1, os_id: 135, os_name: "Windows 11".into() };
        let v: Value = serde_json::from_str(r#"{"Success":"1","IDS":[{"downloadInfo":{
            "Version":"621.47","Name":"GeForce%20Game%20Ready%20Driver","ReleaseDateTime":"Tue Dec 01, 2026",
            "DownloadURLFileSize":"905.12 MB",
            "DownloadURL":"https://international.download.nvidia.com/Windows/621.47/621.47-desktop-win10-win11-64bit-international-dch-whql.exe",
            "IsFeaturePreview":"0",
            "ReleaseNotes":"%3Cp%3EFixes%3C%2Fp%3E%3Cul%3E%3Cli%3EA%20crash%3C%2Fli%3E%3C%2Ful%3E",
            "OtherNotes":"%3Ca%20href%3D%22https%3A%2F%2Fus.download.nvidia.com%2FWindows%2F621.47%2F621.47-win11-win10-release-notes.pdf%22%3ERelease%20Notes%3C%2Fa%3E"}}]}"#).unwrap();
        let l = parse_list(&v, &t).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].kind, Kind::GameReady);
        assert_eq!(l[0].name, "GeForce Game Ready Driver");
        assert!(l[0].pdf.as_deref().unwrap().ends_with("release-notes.pdf"));
        assert!(l[0].notes.contains("A crash"), "{}", l[0].notes);
    }
}
