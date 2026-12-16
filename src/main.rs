#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const UI_HTML: &str = include_str!("../ui/index.html");
const PACK_PREFIX: &str = "foolmoon://pack/";
const USER_AGENT: &str = "MoonHub/0.1.0";

struct CatalogEntry {
    id: &'static str,
    name: &'static str,
    tagline: &'static str,
    role: &'static str,
    badge: &'static str,
    repo: &'static str,
    license: &'static str,
    install_dir: &'static str,
    bin_names: &'static [&'static str],
    proc_names: &'static [&'static str],
}

const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: "launcher",
        name: "FoolMoon Launcher",
        tagline: "Komut Merkezi & Notch",
        role: "Alt+Space anlık 3B/dosya/arşiv ön izleme, adaptif öğrenme motoru, Notch Stüdyo ve bağımsız Win tuşu devralma.",
        badge: "Adaptive · Win",
        repo: "zaorenn/foolmoon-launcher",
        license: "MIT",
        install_dir: "FoolMoon",
        bin_names: &["FoolMoon.exe", "foolmoon.exe"],
        proc_names: &["foolmoon.exe", "foolmoon-launcher.exe"],
    },
    CatalogEntry {
        id: "moonfiles",
        name: "MoonFiles + Peek",
        tagline: "Dosya Gezgini & Hızlı Bakış",
        role: "6–8× paralel sıralama, Ethernet-öncelikli çok gigabit LAN paylaşımı, Named Pipe arama ve 3B dahil Peek ön izleyici.",
        badge: "Peek 3D · 10G LAN",
        repo: "zaorenn/moonfiles",
        license: "MIT",
        install_dir: "MoonFiles",
        bin_names: &["moonfiles.exe"],
        proc_names: &["moonfiles.exe"],
    },
    CatalogEntry {
        id: "moontask",
        name: "MoonTask",
        tagline: "Görev & Sistem İzleyici",
        role: "Düşük RAM tüketimli süreç/telemetri monitörü, akıllı bellek kırpma ve Ctrl+Shift+Esc kısayol devralma.",
        badge: "AGPL-3.0 · GPUI",
        repo: "zaorenn/moontask",
        license: "AGPL-3.0",
        install_dir: "MoonTask",
        bin_names: &["moontask.exe"],
        proc_names: &["moontask.exe"],
    },
    CatalogEntry {
        id: "moonbrowser",
        name: "MoonBrowser",
        tagline: "Nebula-Minimal Tarayıcı",
        role: "Zen/Firefox tabanlı, FxA Sync açık, Betterfox sertleştirmeli ve 3 katmanlı MB-bandı RAM korumalı tarayıcı katmanı.",
        badge: "FxA · RAM Guard",
        repo: "zaorenn/moonbrowser",
        license: "MIT",
        install_dir: "MoonBrowser",
        bin_names: &["moonbrowser.exe"],
        proc_names: &["zen.exe", "firefox.exe"],
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SharedTheme {
    #[serde(default = "default_v")]
    v: u32,
    #[serde(default = "default_base")]
    base: String,
    #[serde(default = "default_name")]
    name: String,
    #[serde(default = "default_accent")]
    accent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paper: Option<String>,
    #[serde(default = "default_material")]
    material: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blur_px: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    specular: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    full_glass: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    depth: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    softness: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radius: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grain: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    yakamoz: Option<bool>,
    #[serde(default)]
    updated_at: u64,
}

fn default_v() -> u32 { 1 }
fn default_base() -> String { "new".into() }
fn default_name() -> String { "Blood Moon Velvet".into() }
fn default_accent() -> String { "#E5383B".into() }
fn default_material() -> String { "matte".into() }

impl Default for SharedTheme {
    fn default() -> Self {
        Self {
            v: 1,
            base: "blood".into(),
            name: "Blood Moon Velvet".into(),
            accent: "#E5383B".into(),
            tint: Some("#110D0F".into()),
            paper: None,
            material: "matte".into(),
            opacity: Some(0.45),
            blur_px: Some(28.0),
            specular: Some(0.65),
            full_glass: Some(true),
            depth: Some(9.0),
            softness: Some(20.0),
            radius: Some(16.0),
            grain: Some(0.03),
            yakamoz: Some(true),
            updated_at: now_ms(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SystemFlags {
    #[serde(default = "default_true")]
    win_key_replace: bool,
    #[serde(default)]
    task_mgr_replace: bool,
    #[serde(default)]
    browser_ram_guard: bool,
    #[serde(default = "default_budget")]
    browser_budget_mb: u32,
}

fn default_true() -> bool { true }
fn default_budget() -> u32 { 350 }

impl Default for SystemFlags {
    fn default() -> Self {
        Self {
            win_key_replace: true,
            task_mgr_replace: false,
            browser_ram_guard: false,
            browser_budget_mb: 350,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct HubConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    github_token: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseInfo {
    id: String,
    repo: String,
    tag: String,
    asset_name: String,
    asset_url: String,
    asset_api_url: String,
    size_bytes: u64,
    notes: String,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppStatus {
    id: String,
    name: String,
    tagline: String,
    role: String,
    badge: String,
    repo: String,
    license: String,
    version: String,
    exe: String,
    installed: bool,
    running: bool,
    pid: Option<u32>,
    ram_mb: Option<f64>,
    proc_count: u32,
    extra: String,
}

static TASKMGR_REPLACE: AtomicBool = AtomicBool::new(false);
static ESC_SWALLOWED: AtomicBool = AtomicBool::new(false);
static RELEASE_CACHE: OnceLock<Mutex<HashMap<String, ReleaseInfo>>> = OnceLock::new();

fn release_cache() -> &'static Mutex<HashMap<String, ReleaseInfo>> {
    RELEASE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn foolmoon_root() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("FoolMoon")
}

fn shared_dir() -> PathBuf {
    foolmoon_root().join("shared")
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

fn atomic_write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, path).or_else(|_| std::fs::write(path, body))
}

fn read_theme_from(path: &Path) -> SharedTheme {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<SharedTheme>(strip_bom(&b)).ok())
        .unwrap_or_default()
}

fn write_theme_to(path: &Path, mut theme: SharedTheme) -> std::io::Result<SharedTheme> {
    theme.v = 1;
    theme.updated_at = now_ms();
    let body = serde_json::to_vec_pretty(&theme)?;
    atomic_write(path, &body)?;
    Ok(theme)
}

fn read_system_flags() -> SystemFlags {
    std::fs::read(shared_dir().join("system.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<SystemFlags>(strip_bom(&b)).ok())
        .unwrap_or_default()
}

fn write_system_flags(flags: &SystemFlags) -> std::io::Result<()> {
    let body = serde_json::to_vec_pretty(flags)?;
    atomic_write(&shared_dir().join("system.json"), &body)?;
    TASKMGR_REPLACE.store(flags.task_mgr_replace, Ordering::Relaxed);
    Ok(())
}

fn read_hub_config() -> HubConfig {
    std::fs::read(shared_dir().join("hub.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<HubConfig>(strip_bom(&b)).ok())
        .unwrap_or_default()
}

fn write_hub_config(cfg: &HubConfig) -> std::io::Result<()> {
    let body = serde_json::to_vec_pretty(cfg)?;
    atomic_write(&shared_dir().join("hub.json"), &body)
}

fn encode_share_code(theme: &SharedTheme) -> Result<String, String> {
    let pack = json!({
        "v": 2,
        "name": theme.name,
        "theme": theme
    });
    let raw = serde_json::to_vec(&pack).map_err(|e| e.to_string())?;
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&raw).map_err(|e| e.to_string())?;
    let deflated = enc.finish().map_err(|e| e.to_string())?;
    Ok(format!("{}{}", PACK_PREFIX, URL_SAFE_NO_PAD.encode(deflated)))
}

fn decode_share_code(code: &str) -> Result<SharedTheme, String> {
    let payload = code
        .trim()
        .strip_prefix(PACK_PREFIX)
        .ok_or_else(|| "Kod 'foolmoon://pack/' ile başlamalı.".to_string())?;
    let deflated = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|e| format!("Geçersiz base64url kodu: {e}"))?;
    let mut dec = DeflateDecoder::new(&deflated[..]);
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw)
        .map_err(|e| format!("Paket açılamadı: {e}"))?;
    let val: Value = serde_json::from_slice(&raw).map_err(|e| format!("Geçersiz JSON: {e}"))?;
    let t = val.get("theme").unwrap_or(&val);
    let mut theme: SharedTheme =
        serde_json::from_value(t.clone()).map_err(|e| format!("Tema okunamadı: {e}"))?;
    if theme.name.trim().is_empty() {
        if let Some(n) = val.get("name").and_then(Value::as_str) {
            theme.name = n.to_string();
        }
    }
    theme.updated_at = now_ms();
    Ok(theme)
}

fn read_apps_registry() -> HashMap<String, Value> {
    let path = shared_dir().join("apps.json");
    let Ok(bytes) = std::fs::read(&path) else {
        return HashMap::new();
    };
    let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(strip_bom(&bytes)) else {
        return HashMap::new();
    };
    map.into_iter().collect()
}

fn register_self() {
    let dir = shared_dir();
    let path = dir.join("apps.json");
    let mut map: serde_json::Map<String, Value> = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(strip_bom(&b)).ok())
        .unwrap_or_default();
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    map.insert(
        "moonhub".into(),
        json!({
            "name": "MoonHub",
            "exe": exe,
            "version": env!("CARGO_PKG_VERSION"),
            "updatedAt": now_ms(),
        }),
    );
    if let Ok(bytes) = serde_json::to_vec_pretty(&map) {
        let _ = atomic_write(&path, &bytes);
    }
}

fn query_running_processes() -> HashMap<String, (u32, f64, u32)> {
    let mut map: HashMap<String, (u32, f64, u32)> = HashMap::new();
    let mut cmd = Command::new("tasklist");
    cmd.args(["/FO", "CSV", "/NH"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let Ok(out) = cmd.output() else {
        return map;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let cols: Vec<&str> = line
            .trim()
            .trim_start_matches('"')
            .trim_end_matches('"')
            .split("\",\"")
            .collect();
        if cols.len() < 5 {
            continue;
        }
        let image = cols[0].to_ascii_lowercase();
        let pid = cols[1].parse::<u32>().unwrap_or(0);
        let digits: String = cols[4].chars().filter(|c| c.is_ascii_digit()).collect();
        let kb = digits.parse::<f64>().unwrap_or(0.0);
        let mb = (kb / 1024.0 * 10.0).round() / 10.0;
        let entry = map.entry(image).or_insert((pid, 0.0, 0));
        entry.1 = ((entry.1 + mb) * 10.0).round() / 10.0;
        entry.2 += 1;
    }
    map
}

fn resolve_exe(reg: &HashMap<String, Value>, entry: &CatalogEntry) -> String {
    if let Some(exe) = reg
        .get(entry.id)
        .and_then(|v| v.get("exe"))
        .and_then(Value::as_str)
    {
        if !exe.is_empty() && Path::new(exe).is_file() {
            return exe.to_string();
        }
    }
    let mut roots = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        roots.push(local.join("FoolMoon").join(entry.install_dir));
        roots.push(local.join(entry.install_dir));
        roots.push(local.join("Programs").join("FoolMoon").join(entry.install_dir));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
        roots.push(pf.join("FoolMoon").join(entry.install_dir));
        roots.push(pf.join(entry.install_dir));
    }
    if let Ok(me) = std::env::current_exe() {
        if let Some(dir) = me.parent() {
            roots.push(dir.to_path_buf());
            if let Some(parent) = dir.parent() {
                roots.push(parent.join(entry.install_dir));
            }
        }
    }
    for root in roots {
        for bin in entry.bin_names {
            let p = root.join(bin);
            if p.is_file() {
                return p.display().to_string();
            }
        }
    }
    String::new()
}

fn find_catalog(id: &str) -> Option<&'static CatalogEntry> {
    CATALOG.iter().find(|c| c.id == id)
}

fn build_ecosystem_status() -> Value {
    let reg = read_apps_registry();
    let procs = query_running_processes();

    let apps: Vec<AppStatus> = CATALOG
        .iter()
        .map(|c| {
            let exe = resolve_exe(&reg, c);
            let ver = reg
                .get(c.id)
                .and_then(|v| v.get("version"))
                .and_then(Value::as_str)
                .unwrap_or("—")
                .to_string();
            let mut found = None;
            for pn in c.proc_names {
                if let Some(info) = procs.get(*pn) {
                    found = Some(*info);
                    break;
                }
            }
            let extra = if c.id == "moonbrowser" {
                let eng = reg
                    .get("moonbrowser")
                    .and_then(|v| v.get("engine"))
                    .and_then(Value::as_str)
                    .unwrap_or("hazır");
                format!("Motor: {eng} · 3 katmanlı MB RAM koruması")
            } else if c.id == "moonfiles" {
                let has_peek = reg
                    .get("moonfiles")
                    .and_then(|v| v.get("peekExe"))
                    .and_then(Value::as_str)
                    .is_some_and(|p| Path::new(p).is_file());
                if has_peek {
                    "Peek (3B dahil) aktif · Named Pipe".into()
                } else {
                    "Ethernet-öncelikli LAN · Named Pipe".into()
                }
            } else if c.id == "launcher" {
                "Win tuşu & tam ekran oyun korumalı".into()
            } else {
                "Akıllı RAM kırpma (-69%) · Ctrl+Shift+Esc".into()
            };
            AppStatus {
                id: c.id.into(),
                name: c.name.into(),
                tagline: c.tagline.into(),
                role: c.role.into(),
                badge: c.badge.into(),
                repo: c.repo.into(),
                license: c.license.into(),
                version: ver,
                installed: !exe.is_empty() && Path::new(&exe).is_file(),
                exe,
                running: found.is_some(),
                pid: found.map(|f| f.0),
                ram_mb: found.map(|f| f.1),
                proc_count: found.map_or(0, |f| f.2),
                extra,
            }
        })
        .collect();

    let habits_path = shared_dir().join("habits.json");
    let habits_bytes = std::fs::metadata(&habits_path).map(|m| m.len()).unwrap_or(0);
    let backups_dir = foolmoon_root().join("backups");
    let backup_count = std::fs::read_dir(&backups_dir)
        .map(|rd| rd.filter_map(Result::ok).count())
        .unwrap_or(0);
    let has_token = !read_hub_config().github_token.trim().is_empty();
    let releases: HashMap<String, ReleaseInfo> = release_cache()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    json!({
        "hubVersion": env!("CARGO_PKG_VERSION"),
        "apps": apps,
        "theme": read_theme_from(&shared_dir().join("theme.json")),
        "system": read_system_flags(),
        "hasToken": has_token,
        "releases": releases,
        "habits": {
            "exists": habits_path.is_file(),
            "bytes": habits_bytes,
            "encrypted": true
        },
        "backups": {
            "count": backup_count,
            "dir": backups_dir.to_string_lossy()
        },
        "sharedDir": shared_dir().to_string_lossy()
    })
}

fn make_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

fn fetch_release_for(entry: &CatalogEntry, token: &str) -> ReleaseInfo {
    let agent = make_agent();
    let url = format!("https://api.github.com/repos/{}/releases?per_page=5", entry.repo);
    let mut req = agent
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json");
    if !token.is_empty() {
        req = req.header("Authorization", &format!("Bearer {token}"));
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(e) => {
            return ReleaseInfo {
                id: entry.id.into(),
                repo: entry.repo.into(),
                tag: String::new(),
                asset_name: String::new(),
                asset_url: String::new(),
                asset_api_url: String::new(),
                size_bytes: 0,
                notes: String::new(),
                error: Some(format!("{e}")),
            };
        }
    };
    let list: Vec<Value> = resp.into_body().read_json().unwrap_or_default();
    let chosen = list.into_iter().find(|r| !r["draft"].as_bool().unwrap_or(false));
    let Some(rel) = chosen else {
        return ReleaseInfo {
            id: entry.id.into(),
            repo: entry.repo.into(),
            tag: String::new(),
            asset_name: String::new(),
            asset_url: String::new(),
            asset_api_url: String::new(),
            size_bytes: 0,
            notes: String::new(),
            error: Some("Yayınlanmış sürüm bekleniyor".into()),
        };
    };
    let tag = rel["tag_name"].as_str().unwrap_or("").to_string();
    let notes = rel["body"].as_str().unwrap_or("").chars().take(180).collect();
    let assets = rel["assets"].as_array().cloned().unwrap_or_default();
    let setup = assets
        .iter()
        .find(|a| {
            let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
            n.ends_with("-setup.exe") || n.ends_with(".exe")
        })
        .cloned();
    if let Some(a) = setup {
        ReleaseInfo {
            id: entry.id.into(),
            repo: entry.repo.into(),
            tag,
            asset_name: a["name"].as_str().unwrap_or("").into(),
            asset_url: a["browser_download_url"].as_str().unwrap_or("").into(),
            asset_api_url: a["url"].as_str().unwrap_or("").into(),
            size_bytes: a["size"].as_u64().unwrap_or(0),
            notes,
            error: None,
        }
    } else {
        ReleaseInfo {
            id: entry.id.into(),
            repo: entry.repo.into(),
            tag,
            asset_name: String::new(),
            asset_url: String::new(),
            asset_api_url: String::new(),
            size_bytes: 0,
            notes,
            error: Some("Bu sürümde .exe kurulum dosyası yok".into()),
        }
    }
}

fn refresh_all_releases() -> HashMap<String, ReleaseInfo> {
    let token = read_hub_config().github_token.trim().to_string();
    let mut handles = Vec::new();
    for entry in CATALOG {
        let tok = token.clone();
        handles.push(std::thread::spawn(move || fetch_release_for(entry, &tok)));
    }
    let mut out = HashMap::new();
    for h in handles {
        if let Ok(info) = h.join() {
            out.insert(info.id.clone(), info);
        }
    }
    if let Ok(mut g) = release_cache().lock() {
        *g = out.clone();
    }
    out
}

fn download_and_install(id: &str, silent: bool) -> Result<String, String> {
    let entry = find_catalog(id).ok_or_else(|| format!("Bilinmeyen uygulama: {id}"))?;
    let token = read_hub_config().github_token.trim().to_string();
    let rel = release_cache()
        .lock()
        .ok()
        .and_then(|g| g.get(id).cloned())
        .filter(|r| !r.asset_name.is_empty())
        .unwrap_or_else(|| fetch_release_for(entry, &token));
    if rel.asset_name.is_empty() {
        return Err(rel.error.unwrap_or_else(|| "Kurulum dosyası bulunamadı (repo private ise token ekleyin).".into()));
    }

    let dl_dir = std::env::temp_dir().join("FoolMoon-Downloads");
    std::fs::create_dir_all(&dl_dir).map_err(|e| e.to_string())?;
    let safe_name: String = rel
        .asset_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    let dest = dl_dir.join(&safe_name);

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into();
    let target_url = if !token.is_empty() && !rel.asset_api_url.is_empty() {
        &rel.asset_api_url
    } else {
        &rel.asset_url
    };
    let mut req = agent
        .get(target_url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/octet-stream");
    if !token.is_empty() {
        req = req.header("Authorization", &format!("Bearer {token}"));
    }
    let resp = req.call().map_err(|e| format!("İndirme hatası: {e}"))?;
    let mut reader = resp.into_body().into_reader();
    let mut file = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    std::io::copy(&mut reader, &mut file).map_err(|e| format!("Yazma hatası: {e}"))?;
    drop(file);

    let mut cmd = Command::new(&dest);
    if silent {
        cmd.arg("/S");
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Kurulum başlatılamadı: {e}"))?;
    Ok(format!("{} ({}) kurulumu başlatıldı", entry.name, rel.tag))
}

fn spawn_hidden(exe: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn sync_moonbrowser() -> String {
    let reg = read_apps_registry();
    let Some(entry) = find_catalog("moonbrowser") else {
        return String::new();
    };
    let exe = resolve_exe(&reg, entry);
    if exe.is_empty() {
        return "MoonBrowser kurulu değil".into();
    }
    match spawn_hidden(&exe, &["sync"]).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Ok(o) => format!("sync hata: {}", String::from_utf8_lossy(&o.stderr).trim()),
        Err(e) => format!("sync başlatılamadı: {e}"),
    }
}

fn trim_moonbrowser() -> Result<Value, String> {
    let reg = read_apps_registry();
    let entry = find_catalog("moonbrowser").ok_or("catalog hatası")?;
    let exe = resolve_exe(&reg, entry);
    if exe.is_empty() {
        return Err("MoonBrowser kurulu değil.".into());
    }
    let out = spawn_hidden(&exe, &["trim"])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("JSON parse hatası: {e}"))
}

fn apply_browser_guard(on: bool, budget_mb: u32) {
    let _ = spawn_hidden("taskkill", &["/IM", "moonbrowser.exe", "/F"]).output();
    if !on {
        return;
    }
    let reg = read_apps_registry();
    if let Some(entry) = find_catalog("moonbrowser") {
        let exe = resolve_exe(&reg, entry);
        if !exe.is_empty() {
            let b = budget_mb.clamp(150, 2048).to_string();
            let _ = spawn_hidden(&exe, &["guard", "--budget-mb", &b])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }
}

fn launch_app(id: &str) -> Result<String, String> {
    let entry = find_catalog(id).ok_or_else(|| format!("Bilinmeyen uygulama: {id}"))?;
    let reg = read_apps_registry();
    let exe = resolve_exe(&reg, entry);
    if exe.is_empty() || !Path::new(&exe).is_file() {
        return Err(format!("{} kurulu değil — İndir & Kur ile ekleyebilirsiniz.", entry.name));
    }
    let mut cmd = Command::new(&exe);
    if id == "moonbrowser" {
        cmd.arg("launch");
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Başlatılamadı: {e}"))?;
    Ok(format!("{} başlatıldı", entry.name))
}

fn stop_app(id: &str) -> Result<String, String> {
    let entry = find_catalog(id).ok_or_else(|| format!("Bilinmeyen uygulama: {id}"))?;
    let mut stopped = false;
    for img in entry.proc_names {
        if let Ok(out) = spawn_hidden("taskkill", &["/IM", img, "/F"]).output() {
            if out.status.success() {
                stopped = true;
            }
        }
    }
    if stopped {
        Ok(format!("{} durduruldu", entry.name))
    } else {
        Err(format!("{} zaten kapalı", entry.name))
    }
}

fn create_backup(root: &Path) -> Result<PathBuf, String> {
    let shared = root.join("shared");
    let dest = root.join("backups").join(format!("backup-{}", now_ms()));
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    for name in ["theme.json", "apps.json", "habits.json", "system.json"] {
        let src = shared.join(name);
        if src.is_file() {
            std::fs::copy(&src, dest.join(name)).map_err(|e| e.to_string())?;
        }
    }
    Ok(dest)
}

#[cfg(windows)]
fn spawn_taskmgr_fallback_hook() {
    let _ = std::thread::Builder::new().name("moonhub-cse-hook".into()).spawn(|| {
        use std::ffi::c_void;
        const WH_KEYBOARD_LL: i32 = 13;
        const WM_KEYDOWN: usize = 0x0100;
        const WM_KEYUP: usize = 0x0101;
        const WM_SYSKEYDOWN: usize = 0x0104;
        const WM_SYSKEYUP: usize = 0x0105;
        const LLKHF_INJECTED: u32 = 0x10;

        #[repr(C)]
        struct KbdLl { vk: u32, scan: u32, flags: u32, time: u32, extra: usize }
        #[repr(C)]
        struct Msg { hwnd: *mut c_void, msg: u32, wp: usize, lp: isize, time: u32, pt: [i32; 2] }

        #[link(name = "user32")]
        extern "system" {
            fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, h: *mut c_void, tid: u32) -> *mut c_void;
            fn CallNextHookEx(h: *mut c_void, code: i32, wp: usize, lp: isize) -> isize;
            fn GetAsyncKeyState(vk: i32) -> i16;
            fn GetMessageW(m: *mut Msg, h: *mut c_void, min: u32, max: u32) -> i32;
            fn TranslateMessage(m: *const Msg) -> i32;
            fn DispatchMessageW(m: *const Msg) -> isize;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        }

        unsafe extern "system" fn proc(code: i32, wp: usize, lp: isize) -> isize {
            if code >= 0 && TASKMGR_REPLACE.load(Ordering::Relaxed) {
                let kb = &*(lp as *const KbdLl);
                if kb.flags & LLKHF_INJECTED == 0 {
                    let down = wp == WM_KEYDOWN || wp == WM_SYSKEYDOWN;
                    let up = wp == WM_KEYUP || wp == WM_SYSKEYUP;
                    let held = |k: i32| (GetAsyncKeyState(k) as u16 & 0x8000) != 0;
                    if down && kb.vk == 0x1B {
                        let ctrl = held(0x11) || held(0xA2) || held(0xA3);
                        let shift = held(0x10) || held(0xA0) || held(0xA1);
                        let alt = held(0x12) || held(0xA4) || held(0xA5);
                        let win = held(0x5B) || held(0x5C);
                        if ctrl && shift && !alt && !win {
                            ESC_SWALLOWED.store(true, Ordering::Relaxed);
                            std::thread::spawn(|| { let _ = launch_app("moontask"); });
                            return 1;
                        }
                    } else if up && kb.vk == 0x1B && ESC_SWALLOWED.swap(false, Ordering::Relaxed) {
                        return 1;
                    }
                }
            }
            CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
        }

        unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            if !SetWindowsHookExW(WH_KEYBOARD_LL, proc, hmod, 0).is_null() {
                let mut m: Msg = std::mem::zeroed();
                while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
    });
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn respond_json(stream: &mut TcpStream, status: &str, val: &Value) {
    let payload = serde_json::to_vec(val).unwrap_or_default();
    respond(stream, status, "application/json; charset=utf-8", &payload);
}

fn handle_client(mut stream: TcpStream) {
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let path = parts[1].split('?').next().unwrap_or("/");

    let mut content_len = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; content_len.min(512 * 1024)];
    if !body.is_empty() {
        let _ = reader.read_exact(&mut body);
    }

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", UI_HTML.as_bytes());
        }
        ("GET", "/api/status") => respond_json(&mut stream, "200 OK", &build_ecosystem_status()),
        ("GET", "/api/releases") => {
            let map = refresh_all_releases();
            respond_json(&mut stream, "200 OK", &json!({ "ok": true, "releases": map }));
        }
        ("GET", "/api/theme") => {
            let theme = read_theme_from(&shared_dir().join("theme.json"));
            let payload = serde_json::to_vec(&theme).unwrap_or_default();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", &payload);
        }
        ("POST", "/api/theme") => match serde_json::from_slice::<SharedTheme>(&body) {
            Ok(incoming) => match write_theme_to(&shared_dir().join("theme.json"), incoming) {
                Ok(saved) => {
                    let browser_sync = sync_moonbrowser();
                    respond_json(&mut stream, "200 OK", &json!({ "ok": true, "theme": saved, "browserSync": browser_sync }));
                }
                Err(e) => respond_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": e.to_string() })),
            },
            Err(e) => respond_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": e.to_string() })),
        },
        ("POST", "/api/system") => match serde_json::from_slice::<SystemFlags>(&body) {
            Ok(flags) => match write_system_flags(&flags) {
                Ok(()) => {
                    apply_browser_guard(flags.browser_ram_guard, flags.browser_budget_mb);
                    respond_json(&mut stream, "200 OK", &json!({ "ok": true, "system": flags }));
                }
                Err(e) => respond_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": e.to_string() })),
            },
            Err(e) => respond_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": e.to_string() })),
        },
        ("POST", "/api/token") => {
            let tok = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v["token"].as_str().map(str::trim).map(String::from))
                .unwrap_or_default();
            let cfg = HubConfig { github_token: tok.clone() };
            match write_hub_config(&cfg) {
                Ok(()) => respond_json(&mut stream, "200 OK", &json!({ "ok": true, "hasToken": !tok.is_empty() })),
                Err(e) => respond_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": e.to_string() })),
            }
        }
        ("POST", "/api/install") => {
            let val = serde_json::from_slice::<Value>(&body).unwrap_or_default();
            let id = val["id"].as_str().unwrap_or("");
            let silent = val["silent"].as_bool().unwrap_or(false);
            match download_and_install(id, silent) {
                Ok(msg) => respond_json(&mut stream, "200 OK", &json!({ "ok": true, "message": msg })),
                Err(err) => respond_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": err })),
            }
        }
        ("POST", "/api/launch") => {
            let id = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v["id"].as_str().map(String::from)).unwrap_or_default();
            match launch_app(&id) {
                Ok(msg) => respond_json(&mut stream, "200 OK", &json!({ "ok": true, "message": msg })),
                Err(err) => respond_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": err })),
            }
        }
        ("POST", "/api/stop") => {
            let id = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v["id"].as_str().map(String::from)).unwrap_or_default();
            match stop_app(&id) {
                Ok(msg) => respond_json(&mut stream, "200 OK", &json!({ "ok": true, "message": msg })),
                Err(err) => respond_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": err })),
            }
        }
        ("POST", "/api/trim") => match trim_moonbrowser() {
            Ok(val) => respond_json(&mut stream, "200 OK", &val),
            Err(err) => respond_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": err })),
        },
        ("POST", "/api/pack/export") => {
            let theme = read_theme_from(&shared_dir().join("theme.json"));
            match encode_share_code(&theme) {
                Ok(code) => respond_json(&mut stream, "200 OK", &json!({ "ok": true, "code": code })),
                Err(err) => respond_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": err })),
            }
        }
        ("POST", "/api/pack/import") => {
            let code = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v["code"].as_str().map(String::from)).unwrap_or_default();
            match decode_share_code(&code) {
                Ok(theme) => match write_theme_to(&shared_dir().join("theme.json"), theme) {
                    Ok(saved) => {
                        let browser_sync = sync_moonbrowser();
                        respond_json(&mut stream, "200 OK", &json!({ "ok": true, "theme": saved, "browserSync": browser_sync }));
                    }
                    Err(e) => respond_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": e.to_string() })),
                },
                Err(err) => respond_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": err })),
            }
        }
        ("POST", "/api/backup") => match create_backup(&foolmoon_root()) {
            Ok(dest) => respond_json(&mut stream, "200 OK", &json!({ "ok": true, "path": dest.to_string_lossy() })),
            Err(err) => respond_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": err })),
        },
        _ => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", b"Not Found"),
    }
}

fn open_native_window(url: &str) {
    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ];
    let profile = std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("FoolMoon").join("hub-shell"))
        .unwrap_or_else(|| std::env::temp_dir().join("moonhub-shell"));

    for edge in candidates {
        if Path::new(edge).is_file() {
            let _ = Command::new(edge)
                .arg(format!("--app={url}"))
                .arg("--window-size=1260,820")
                .arg(format!("--user-data-dir={}", profile.display()))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            return;
        }
    }
}

fn main() {
    register_self();
    let flags = read_system_flags();
    TASKMGR_REPLACE.store(flags.task_mgr_replace, Ordering::Relaxed);
    if flags.browser_ram_guard {
        apply_browser_guard(true, flags.browser_budget_mb);
    }

    let args: Vec<String> = std::env::args().collect();
    let serve_only = args.iter().any(|a| a == "--serve");
    let port: u16 = args
        .windows(2)
        .find(|w| w[0] == "--port")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(47891);

    let listener = TcpListener::bind(("127.0.0.1", port))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .expect("Failed to bind local MoonHub port");
    let actual_port = listener.local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{actual_port}");

    #[cfg(windows)]
    if !serve_only {
        spawn_taskmgr_fallback_hook();
    }

    if !serve_only {
        open_native_window(&url);
    }

    for stream in listener.incoming().flatten() {
        std::thread::spawn(move || handle_client(stream));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_round_trip_matches_v2_protocol() {
        let t = SharedTheme {
            v: 1,
            base: "new".into(),
            name: "Editorial Cream".into(),
            accent: "#B8452F".into(),
            tint: None,
            paper: Some("#F5EFE6".into()),
            material: "paper".into(),
            opacity: None, blur_px: None, specular: None, full_glass: None,
            depth: None, softness: None, radius: None, grain: None, yakamoz: None,
            updated_at: 0,
        };
        let code = encode_share_code(&t).unwrap();
        assert!(code.starts_with("foolmoon://pack/"));
        let decoded = decode_share_code(&code).unwrap();
        assert_eq!(decoded.name, "Editorial Cream");
        assert_eq!(decoded.accent, "#B8452F");
        assert_eq!(decoded.paper.as_deref(), Some("#F5EFE6"));
        assert_eq!(decoded.material, "paper");
    }

    #[test]
    fn reads_bom_prefixed_theme_and_omits_null_fields() {
        let dir = std::env::temp_dir().join(format!("moonhub-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shared = dir.join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let mut raw = vec![0xEF, 0xBB, 0xBF];
        raw.extend_from_slice(
            br##"{"v":1,"base":"new","name":"Nebula","accent":"#8B5CF6","tint":"#17132A","material":"matte"}"##,
        );
        let tf = shared.join("theme.json");
        std::fs::write(&tf, raw).unwrap();
        let theme = read_theme_from(&tf);
        assert_eq!(theme.name, "Nebula");
        assert_eq!(theme.accent, "#8B5CF6");
        write_theme_to(&tf, theme).unwrap();
        let written = std::fs::read_to_string(&tf).unwrap();
        assert!(!written.contains("null"), "theme.json must omit null fields");
        let backup = create_backup(&dir).unwrap();
        assert!(backup.join("theme.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
