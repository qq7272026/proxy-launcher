//! Proxy Launcher —— 给指定程序注入代理环境变量与 Chromium 代理参数的小工具。
//!
//! 用法：直接运行打开 GUI；`proxy-launcher.exe --discover` 仅打印自动发现结果。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::BTreeMap;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use serde::{Deserialize, Serialize};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

mod app_icons;
mod gui;
mod icon_data;

const APP_TITLE: &str = "Proxy Launcher · 代理启动器";
const DEFAULT_BYPASS: &str = "localhost;127.0.0.1;::1;10.*;192.168.*;*.local";

// ---------------------------------------------------------------------------
// 配置
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
struct AppEntry {
    name: String,
    path: String,
    #[serde(default)]
    args: String,
    #[serde(default)]
    bypass: String,
    #[serde(default = "default_true")]
    chromium_args: bool,
    #[serde(default)]
    profile_dir: String,
    #[serde(default = "default_true")]
    kill_existing: bool,
    /// WebView2 应用（如 Muse）：通过 HKLM 策略给 WebView2 注入代理参数，需要管理员权限。
    #[serde(default)]
    webview2_policy: bool,
    /// 命令行工具（如 Claude Code）：通过 Windows Terminal 打开独立窗口运行。
    #[serde(default)]
    terminal: bool,
    /// 选择性 MITM 目录（含 proxy3.py / mkcert.py / zh.js / zh-watch.js，来自 ag-fix）。
    /// 留空表示不启用；Antigravity 会自动探测 %LOCALAPPDATA%\ag-fix。
    #[serde(default)]
    mitm_dir: String,
    /// 本地 MITM 监听端口（默认 8443）。0 视为 8443。
    #[serde(default = "default_mitm_port")]
    mitm_port: u16,
    /// 传给应用的 --remote-debugging-port；0 表示不传。仅 MITM 应用使用。
    #[serde(default = "default_cdp_port")]
    cdp_port: u16,
    /// 启动后运行 zh-watch.js 通过 CDP 注入中文界面（Antigravity）。仅 MITM 应用使用。
    #[serde(default = "default_true")]
    zh_watch: bool,
    /// Python 解释器路径（留空自动探测，MITM 代理需要 Python 3 + cryptography）。
    #[serde(default)]
    python_path: String,
    /// Node 解释器路径（留空自动探测，zh-watch 需要 Node 22+）。
    #[serde(default)]
    node_path: String,
}

fn default_mitm_port() -> u16 {
    8443
}

fn default_cdp_port() -> u16 {
    9222
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct AppConfig {
    proxy_host: String,
    proxy_port: u16,
    #[serde(default = "default_bypass")]
    bypass: String,
    #[serde(default = "default_apps")]
    apps: Vec<AppEntry>,
}

fn default_bypass() -> String {
    DEFAULT_BYPASS.to_string()
}

fn default_apps() -> Vec<AppEntry> {
    vec![
        AppEntry {
            name: "Antigravity".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: true,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: false,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 9222,
            zh_watch: true,
            python_path: String::new(),
            node_path: String::new(),
        },
        AppEntry {
            name: "Codex".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: true,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: false,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        },
        AppEntry {
            name: "Chrome（谷歌浏览器）".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: true,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: false,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        },
        AppEntry {
            name: "Muse".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: false,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: true,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        },
        AppEntry {
            name: "Telegram".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: false,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: false,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        },
        AppEntry {
            name: "Orca".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: true,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: false,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        },
        AppEntry {
            name: "t3code".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: true,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: false,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        },
        AppEntry {
            name: "Claude Code".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: false,
            profile_dir: String::new(),
            kill_existing: false,
            webview2_policy: false,
            terminal: true,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        },
    ]
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            proxy_host: "127.0.0.1".into(),
            proxy_port: 7897,
            bypass: DEFAULT_BYPASS.into(),
            apps: default_apps(),
        }
    }
}

fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ProxyLauncher")
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

/// 读取配置；不存在的文件使用默认值，损坏或不可读的配置返回错误。
fn load_config() -> Result<AppConfig, String> {
    let path = config_path();
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let text =
        fs::read_to_string(&path).map_err(|e| format!("无法读取配置 {}：{}", path.display(), e))?;
    serde_json::from_str(&text).map_err(|e| format!("配置格式错误 {}：{}", path.display(), e))
}

/// 先写同目录临时文件，再替换正式配置，避免写盘中途留下半个 JSON。
fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录：{}", e))?;
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let target = dir.join("config.json");
    let temporary = dir.join("config.json.tmp");
    fs::write(&temporary, text).map_err(|e| format!("无法写入配置：{}", e))?;
    fs::rename(&temporary, &target).map_err(|e| {
        let _ = fs::remove_file(&temporary);
        format!("无法替换配置：{}", e)
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AppPathState {
    Unconfigured,
    Missing,
    Unsupported,
    Ready,
}

/// 将路径缺失与文件类型不支持分开，避免把任意文件显示为可执行程序。
fn app_path_state(path: &str) -> AppPathState {
    let path = path.trim();
    if path.is_empty() {
        return AppPathState::Unconfigured;
    }
    let path = Path::new(path);
    if !path.is_file() {
        return AppPathState::Missing;
    }
    let supported = path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            ["exe", "bat", "cmd"]
                .iter()
                .any(|x| ext.eq_ignore_ascii_case(x))
        });
    if supported {
        AppPathState::Ready
    } else {
        AppPathState::Unsupported
    }
}

// ---------------------------------------------------------------------------
// 路径自动发现
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_requires_a_supported_existing_file() {
        assert_eq!(app_path_state(""), AppPathState::Unconfigured);
        let txt = std::env::temp_dir().join("proxy-launcher-invalid.txt");
        fs::write(&txt, "not a program").unwrap();
        assert_eq!(
            app_path_state(txt.to_str().unwrap()),
            AppPathState::Unsupported
        );
        assert_eq!(
            app_path_state("proxy-launcher-not-found.exe"),
            AppPathState::Missing
        );
        fs::remove_file(txt).unwrap();
    }

    #[test]
    fn bypass_formats_keep_their_respective_separators() {
        let input = "localhost;127.0.0.1;10.*".to_string();
        assert_eq!(bypass_to_chromium(&input), input);
        assert_eq!(bypass_to_no_proxy(&input), "localhost,127.0.0.1,10.*");
    }
}

fn env_local_appdata() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

fn reg_app_path(root: winreg::HKEY, exe: &str) -> Option<PathBuf> {
    let key = format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}",
        exe
    );
    let hk = RegKey::predef(root);
    let k = hk.open_subkey(&key).ok()?;
    let v: String = k.get_value("").ok()?;
    let p = PathBuf::from(v.trim_matches('"'));
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

fn discover_chrome() -> Option<PathBuf> {
    // 用户级 App Paths 优先（便携版会写这里），其次机器级
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Some(p) = reg_app_path(root, "chrome.exe") {
            return Some(p);
        }
    }
    let cands = [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files\Chromium\Application\chrome.exe",
    ];
    cands.iter().map(PathBuf::from).find(|p| p.exists())
}

fn discover_antigravity() -> Option<PathBuf> {
    if let Some(local) = env_local_appdata() {
        let direct = [
            local
                .join("Programs")
                .join("antigravity")
                .join("Antigravity.exe"),
            local
                .join("Programs")
                .join("Antigravity")
                .join("Antigravity.exe"),
            local
                .join("Programs")
                .join("antigravity")
                .join("antigravity.exe"),
        ];
        for p in direct {
            if p.exists() {
                return Some(p);
            }
        }
        // 扫一遍 Programs 下的子目录
        if let Ok(rd) = fs::read_dir(local.join("Programs")) {
            for e in rd.flatten() {
                let p = e.path();
                for name in ["Antigravity.exe", "antigravity.exe"] {
                    let cand = p.join(name);
                    if cand.exists() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    None
}

fn parse_version(name: &str) -> Vec<u64> {
    // 从 "OpenAI.Codex_26.1218.6710.0_x64__..." 里抠出版本号
    let after = name.split('_').nth(1).unwrap_or("");
    after
        .split('.')
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

fn discover_codex() -> Option<PathBuf> {
    let mut found: Vec<(Vec<u64>, PathBuf)> = Vec::new();

    // 1) 直接扫 WindowsApps 目录
    let wa = PathBuf::from(r"C:\Program Files\WindowsApps");
    if let Ok(rd) = fs::read_dir(&wa) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("OpenAI.Codex_") || name.contains("PrimaryRuntime") {
                continue;
            }
            let base = e.path();
            for rel in [
                r"app\ChatGPT.exe",
                r"app\Codex.exe",
                r"app\resources\codex.exe",
            ] {
                let cand = base.join(rel);
                if cand.exists() {
                    found.push((parse_version(&name), cand));
                    break;
                }
            }
        }
    }

    // 2) 目录读不到时退回 PowerShell
    if found.is_empty() {
        if let Some(loc) = powershell_get_codex_location() {
            let base = PathBuf::from(loc.trim());
            for rel in [r"app\ChatGPT.exe", r"app\Codex.exe"] {
                let cand = base.join(rel);
                if cand.exists() {
                    return Some(cand);
                }
            }
        }
    }

    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.pop().map(|(_, p)| p)
}

fn powershell_get_codex_location() -> Option<String> {
    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-Command",
        "(Get-AppxPackage -Name OpenAI.Codex | Sort-Object Version | Select-Object -Last 1).InstallLocation",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn discover_muse() -> Option<PathBuf> {
    let wa = PathBuf::from(r"C:\Program Files\WindowsApps");
    let mut found: Vec<(Vec<u64>, PathBuf)> = Vec::new();
    if let Ok(rd) = fs::read_dir(&wa) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("Facebook.Muse_") {
                continue;
            }
            let cand = e.path().join("Muse.Root.exe");
            if cand.exists() {
                found.push((parse_version(&name), cand));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.pop().map(|(_, p)| p)
}

fn discover_telegram() -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Some(p) = reg_app_path(root, "Telegram.exe") {
            cands.push(p);
        }
    }
    if let Some(local) = env_local_appdata() {
        cands.push(local.join("Telegram Desktop").join("Telegram.exe"));
        if let Ok(rd) = fs::read_dir(local.join("Programs")) {
            for e in rd.flatten() {
                cands.push(e.path().join("Telegram Desktop").join("Telegram.exe"));
                cands.push(e.path().join("Telegram.exe"));
            }
        }
    }
    for base in [
        r"C:\Program Files\Telegram Desktop\Telegram.exe",
        r"C:\Program Files (x86)\Telegram Desktop\Telegram.exe",
    ] {
        cands.push(PathBuf::from(base));
    }
    // 扫描所有固定盘的常见安装目录
    for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
        cands.push(PathBuf::from(format!(
            r"{}:\software\Telegram Desktop\Telegram.exe",
            drive
        )));
        cands.push(PathBuf::from(format!(
            r"{}:\Program Files\Telegram Desktop\Telegram.exe",
            drive
        )));
        cands.push(PathBuf::from(format!(
            r"{}:\Apps\Telegram Desktop\Telegram.exe",
            drive
        )));
    }
    if let Some(p) = cands.iter().find(|p| p.exists()) {
        return Some(p.clone());
    }
    // 最后兜底：从运行中的进程找
    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-Command",
        "(Get-Process -Name Telegram -ErrorAction SilentlyContinue | Select-Object -First 1).Path",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

fn discover_claude() -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(profile);
        cands.push(p.join(".local").join("bin").join("claude.exe"));
        cands.push(p.join(".local").join("bin").join("claude.cmd"));
        cands.push(p.join(".claude").join("local").join("claude.exe"));
    }
    if let Some(roaming) = std::env::var_os("APPDATA") {
        let npm = PathBuf::from(roaming).join("npm");
        cands.push(npm.join("claude.cmd"));
        cands.push(npm.join("claude.exe"));
        cands.push(
            npm.join("node_modules")
                .join("@anthropic-ai")
                .join("claude-code")
                .join("cli.js"),
        );
    }
    if let Some(local) = env_local_appdata() {
        cands.push(local.join("Programs").join("claude").join("claude.exe"));
        cands.push(local.join("AnthropicClaude").join("claude.exe"));
        cands.push(local.join("Programs").join("Claude").join("Claude.exe"));
    }
    // 其他用户目录（例如曾用 Administrator 安装过原生版）
    for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
        let users = PathBuf::from(format!("{}:\\Users", drive));
        if let Ok(rd) = fs::read_dir(&users) {
            for e in rd.flatten() {
                let base = e.path();
                cands.push(base.join(".local").join("bin").join("claude.exe"));
                cands.push(base.join(".local").join("bin").join("claude.cmd"));
                cands.push(base.join(".claude").join("local").join("claude.exe"));
                cands.push(
                    base.join("AppData")
                        .join("Roaming")
                        .join("npm")
                        .join("claude.cmd"),
                );
                cands.push(
                    base.join("AppData")
                        .join("Local")
                        .join("Programs")
                        .join("claude")
                        .join("claude.exe"),
                );
            }
        }
    }
    if let Some(p) = cands.iter().find(|p| p.is_file()) {
        return Some(p.clone());
    }
    // PATH 中查找
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["claude.exe", "claude.cmd", "claude.bat"] {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn discover_desktop_app(names: &[&str], folders: &[&str]) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for name in names {
            if let Some(p) = reg_app_path(root, name) {
                cands.push(p);
            }
        }
    }
    if let Some(local) = env_local_appdata() {
        let programs = local.join("Programs");
        for folder in folders {
            for name in names {
                cands.push(programs.join(folder).join(name));
                cands.push(local.join(folder).join(name));
            }
        }
    }
    for base in [r"C:\Program Files", r"C:\Program Files (x86)"] {
        for folder in folders {
            for name in names {
                cands.push(PathBuf::from(base).join(folder).join(name));
            }
        }
    }
    cands.into_iter().find(|p| p.is_file())
}

fn discover_orca() -> Option<PathBuf> {
    discover_desktop_app(&["Orca.exe", "orca.exe"], &["Orca", "orca"])
}

fn discover_t3code() -> Option<PathBuf> {
    discover_desktop_app(
        &["t3code.exe", "T3 Code.exe", "T3Code.exe"],
        &["t3code", "T3Code", "T3 Code"],
    )
}

fn discover_by_name(name: &str) -> Option<PathBuf> {
    let n = name.to_lowercase();
    if n.contains("antigravity") {
        discover_antigravity()
    } else if n.contains("orca") {
        discover_orca()
    } else if n.contains("t3code") || n.contains("t3 code") {
        discover_t3code()
    } else if n.contains("codex") {
        discover_codex()
    } else if n.contains("claude") {
        discover_claude()
    } else if n.contains("muse") {
        discover_muse()
    } else if n.contains("telegram") {
        discover_telegram()
    } else if n.contains("chrome") || n.contains("谷歌") || n.contains("浏览器") {
        discover_chrome()
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// 代理工具函数
// ---------------------------------------------------------------------------

/// 把 host + port 规整成 http://host:port 形式；host 自带 scheme 或端口时以 host 为准。
fn build_proxy_url(host: &str, port: u16) -> String {
    let h = host.trim();
    let h = if h.is_empty() { "127.0.0.1" } else { h };
    let (scheme, rest) = if let Some(idx) = h.find("://") {
        (&h[..idx], &h[idx + 3..])
    } else {
        ("http", h)
    };
    // 判断 rest 是否已经带端口（排除 IPv6 里的冒号）
    let has_port = if rest.starts_with('[') {
        rest.contains("]:")
    } else {
        let colons = rest.matches(':').count();
        colons == 1
    };
    if has_port {
        format!("{}://{}", scheme, rest)
    } else {
        format!("{}://{}:{}", scheme, rest, port)
    }
}

fn bypass_to_chromium(bypass: &str) -> String {
    bypass
        .split(|c| c == ';' || c == ',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(";")
}

fn bypass_to_no_proxy(bypass: &str) -> String {
    bypass
        .split(|c| c == ';' || c == ',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(",")
}

/// 极简命令行拆分，支持双引号包裹的参数。
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => in_quote = !in_quote,
            ' ' | '\t' if !in_quote => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            '\\' if in_quote => {
                if let Some(&next) = chars.peek() {
                    if next == '"' || next == '\\' {
                        cur.push(next);
                        chars.next();
                    } else {
                        cur.push(c);
                    }
                } else {
                    cur.push(c);
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn port_reachable(host: &str, port: u16) -> bool {
    let h = host
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_start_matches("socks5://")
        .trim_start_matches("socks5h://");
    let host_only = if let Some(stripped) = h.strip_prefix('[') {
        stripped.split(']').next().unwrap_or("").to_string()
    } else {
        h.split(':').next().unwrap_or("").to_string()
    };
    let addr_str = format!("{}:{}", host_only, port);
    match addr_str.parse::<SocketAddr>() {
        Ok(addr) => TcpStream::connect_timeout(&addr, Duration::from_millis(800)).is_ok(),
        Err(_) => {
            use std::net::ToSocketAddrs;
            match addr_str.to_socket_addrs() {
                Ok(mut it) => it.next().map_or(false, |a| {
                    TcpStream::connect_timeout(&a, Duration::from_millis(800)).is_ok()
                }),
                Err(_) => false,
            }
        }
    }
}

/// 列出可执行文件路径与目标一致的进程 PID。
fn existing_pids_for(path: &Path) -> Vec<u32> {
    let target = path.display().to_string().replace('\'', "''");
    let script = format!(
        "$p = '{}'; Get-CimInstance Win32_Process | Where-Object {{ $_.ExecutablePath -eq $p }} | ForEach-Object {{ $_.ProcessId }}",
        target
    );
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.trim().parse::<u32>().ok())
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// 结束指定 PID（连同子进程）。
fn kill_pids(pids: &[u32]) -> usize {
    let mut killed = 0usize;
    for pid in pids {
        let mut k = Command::new("taskkill");
        k.args(["/F", "/T", "/PID", &pid.to_string()]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            k.creation_flags(0x0800_0000);
        }
        if let Ok(o) = k.output() {
            let text = String::from_utf8_lossy(&o.stdout);
            if text.contains("SUCCESS") || text.contains("成功") {
                killed += 1;
            }
        }
    }
    killed
}

fn timestamp() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

// ---------------------------------------------------------------------------
// WebView2 策略（Muse 这类基于 WebView2 的应用）
// ---------------------------------------------------------------------------

const WEBVIEW2_POLICY_KEY: &str =
    r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments";

/// 把代理参数写进 WebView2 的 AdditionalBrowserArguments 策略（HKLM，需要管理员）。
/// 键名是浏览器宿主 exe 的文件名，比如 `Muse.Root.exe`。
fn set_webview2_policy(exe_name: &str, args: &str) -> Result<(), String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let (key, _) = hklm
        .create_subkey(WEBVIEW2_POLICY_KEY)
        .map_err(|e| format!("写入 WebView2 策略失败（需要管理员权限）：{}", e))?;
    key.set_value(exe_name, &args)
        .map_err(|e| format!("写入 WebView2 策略值失败：{}", e))?;
    Ok(())
}

#[allow(dead_code)]
fn remove_webview2_policy(exe_name: &str) {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(key) = hklm.open_subkey_with_flags(WEBVIEW2_POLICY_KEY, winreg::enums::KEY_WRITE) {
        let _ = key.delete_value(exe_name);
    }
}

/// 找出命令行里带指定宿主 exe 名的 WebView2 进程（Muse 退出后浏览器进程可能残留）。
fn webview2_child_pids(exe_name: &str) -> Vec<u32> {
    let safe = exe_name.replace('\'', "''");
    let script = format!(
        "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object {{ $_.CommandLine -like '*{}*' }} | ForEach-Object {{ $_.ProcessId }}",
        safe
    );
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.trim().parse::<u32>().ok())
            .collect(),
        Err(_) => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// 选择性 MITM（Antigravity）：本地 proxy3.py 拦截才能去掉地区限制
// ---------------------------------------------------------------------------

fn resolve_mitm_dir(app: &AppEntry) -> Option<PathBuf> {
    let explicit = app.mitm_dir.trim();
    if !explicit.is_empty() {
        let p = PathBuf::from(explicit);
        if p.join("proxy3.py").exists() {
            return Some(p);
        }
        return None;
    }
    let name = app.name.to_lowercase();
    if !name.contains("antigravity") && !name.contains("gravity") {
        return None;
    }
    let base = env_local_appdata()?;
    let p = base.join("ag-fix");
    if p.join("proxy3.py").exists() {
        Some(p)
    } else {
        None
    }
}

fn which_exe(names: &[&str]) -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for n in names {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn detect_python(app: &AppEntry) -> Option<PathBuf> {
    let explicit = app.python_path.trim();
    if !explicit.is_empty() {
        let p = PathBuf::from(explicit);
        return if p.is_file() { Some(p) } else { None };
    }
    if let Some(p) = which_exe(&["python.exe", "python3.exe"]) {
        return Some(p);
    }
    let mut cands: Vec<PathBuf> = vec![
        PathBuf::from(r"F:\python\python3.11\python.exe"),
        PathBuf::from(r"C:\Python311\python.exe"),
        PathBuf::from(r"C:\Python312\python.exe"),
    ];
    if let Some(la) = env_local_appdata() {
        cands.push(la.join(r"Programs\Python\Python311\python.exe"));
        cands.push(la.join(r"Programs\Python\Python312\python.exe"));
        cands.push(la.join(r"Programs\Python\Python313\python.exe"));
    }
    cands.into_iter().find(|p| p.is_file())
}

fn detect_node(app: &AppEntry) -> Option<PathBuf> {
    let explicit = app.node_path.trim();
    if !explicit.is_empty() {
        let p = PathBuf::from(explicit);
        return if p.is_file() { Some(p) } else { None };
    }
    if let Some(p) = which_exe(&["node.exe"]) {
        return Some(p);
    }
    let cand = PathBuf::from(r"C:\Program Files\nodejs\node.exe");
    if cand.is_file() {
        Some(cand)
    } else {
        None
    }
}

fn host_port_from_url(url: &str) -> (String, u16) {
    let rest = url.split("://").nth(1).unwrap_or(url).trim_end_matches('/');
    if let Some(stripped) = rest.strip_prefix('[') {
        if let Some((host, tail)) = stripped.split_once("]") {
            let port = tail
                .strip_prefix(':')
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(80);
            return (host.to_string(), port);
        }
    }
    match rest.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().unwrap_or(80)),
        None => (rest.to_string(), 80),
    }
}

#[derive(Clone, Debug)]
struct MitmPlan {
    dir: PathBuf,
    port: u16,
    upstream_host: String,
    upstream_port: u16,
    cdp_port: u16,
    zh_watch: bool,
    python: Option<PathBuf>,
    node: Option<PathBuf>,
}

/// 解析某个应用的 MITM 计划；未启用时返回 None。
fn resolve_mitm_plan(app: &AppEntry, cfg: &AppConfig) -> Option<MitmPlan> {
    let dir = resolve_mitm_dir(app)?;
    let upstream_url = build_proxy_url(&cfg.proxy_host, cfg.proxy_port);
    let (upstream_host, upstream_port) = host_port_from_url(&upstream_url);
    let port = if app.mitm_port == 0 {
        8443
    } else {
        app.mitm_port
    };
    Some(MitmPlan {
        dir,
        port,
        upstream_host,
        upstream_port,
        cdp_port: app.cdp_port,
        zh_watch: app.zh_watch,
        python: detect_python(app),
        node: detect_node(app),
    })
}

fn read_tail(path: &Path, max_bytes: usize) -> String {
    let Ok(data) = fs::read(path) else {
        return String::new();
    };
    let start = data.len().saturating_sub(max_bytes);
    String::from_utf8_lossy(&data[start..]).to_string()
}

fn kill_proxy3_processes() {
    let script = "Get-CimInstance Win32_Process -Filter \"Name='python.exe'\" | Where-Object { $_.CommandLine -like '*proxy3.py*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }";
    let _ = run_powershell(script);
}

/// 确保本地 MITM 代理在监听；上游与配置不一致时重启它。
fn ensure_mitm_proxy(plan: &MitmPlan) -> Result<String, String> {
    let listening = port_reachable("127.0.0.1", plan.port);
    if listening {
        let banner = format!("upstream {}:{}", plan.upstream_host, plan.upstream_port);
        let tail = read_tail(&plan.dir.join("out.log"), 64 * 1024);
        if tail.contains(&banner) {
            return Ok(format!(
                "MITM 代理已在 127.0.0.1:{} 运行（{}）",
                plan.port, banner
            ));
        }
        kill_proxy3_processes();
        std::thread::sleep(Duration::from_millis(400));
    }

    let python = plan.python.clone().ok_or_else(|| {
        "未找到 Python（proxy3.py 需要 Python 3 + cryptography），请在配置里填写 Python 路径"
            .to_string()
    })?;

    let out_path = plan.dir.join("out.log");
    let err_path = plan.dir.join("err.log");
    let out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out_path)
        .map_err(|e| format!("无法打开 {}：{}", out_path.display(), e))?;
    let err = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&err_path)
        .map_err(|e| format!("无法打开 {}：{}", err_path.display(), e))?;

    let mut cmd = Command::new(&python);
    cmd.arg("proxy3.py");
    cmd.current_dir(&plan.dir);
    cmd.env("MITM_PORT", plan.port.to_string());
    cmd.env("UPSTREAM_HOST", &plan.upstream_host);
    cmd.env("UPSTREAM_PORT", plan.upstream_port.to_string());
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd.stdout(Stdio::from(out));
    cmd.stderr(Stdio::from(err));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.spawn()
        .map_err(|e| format!("启动 MITM 代理失败（{}）：{}", python.display(), e))?;

    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(250));
        if port_reachable("127.0.0.1", plan.port) {
            return Ok(format!(
                "MITM 代理已启动：127.0.0.1:{} → 上游 {}:{}",
                plan.port, plan.upstream_host, plan.upstream_port
            ));
        }
    }
    let tail = read_tail(&plan.dir.join("err.log"), 4096);
    let tail = tail.trim();
    Err(format!(
        "MITM 代理未能在 127.0.0.1:{} 监听（{}）。{}",
        plan.port,
        python.display(),
        if tail.is_empty() {
            String::new()
        } else {
            format!(" stderr：{}", tail)
        }
    ))
}

/// 启动 zh-watch.js（CDP 注入中文界面）；已在运行则跳过。
fn ensure_zh_watch(plan: &MitmPlan) -> Result<String, String> {
    if !plan.zh_watch || plan.cdp_port == 0 {
        return Ok(String::new());
    }
    let zh_js = plan.dir.join("zh.js");
    let watch_js = plan.dir.join("zh-watch.js");
    if !zh_js.exists() || !watch_js.exists() {
        return Ok(String::new());
    }
    let node = match &plan.node {
        Some(n) => n.clone(),
        None => return Ok("zh-watch 需要 Node.js，未找到 node.exe，已跳过".into()),
    };
    let script = "Get-CimInstance Win32_Process -Filter \"Name='node.exe'\" | Where-Object { $_.CommandLine -like '*zh-watch.js*' } | ForEach-Object { $_.ProcessId }";
    if let Some(existing) = run_powershell(script) {
        if !existing.trim().is_empty() {
            return Ok(String::new());
        }
    }
    let out_path = plan.dir.join("zh-out.log");
    let err_path = plan.dir.join("zh-err.log");
    let out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out_path)
        .map_err(|e| format!("无法打开 {}：{}", out_path.display(), e))?;
    let err = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&err_path)
        .map_err(|e| format!("无法打开 {}：{}", err_path.display(), e))?;

    let mut cmd = Command::new(&node);
    cmd.arg(&watch_js);
    cmd.arg(plan.cdp_port.to_string());
    cmd.arg(&zh_js);
    cmd.arg("3000");
    cmd.current_dir(&plan.dir);
    cmd.stdout(Stdio::from(out));
    cmd.stderr(Stdio::from(err));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn()
        .map_err(|e| format!("启动 zh-watch 失败（{}）：{}", node.display(), e))?;
    Ok(format!("中文界面注入已启动（CDP :{}）", plan.cdp_port))
}

// ---------------------------------------------------------------------------
// 启动逻辑
// ---------------------------------------------------------------------------

fn resolve_launch_params(
    app: &AppEntry,
    cfg: &AppConfig,
    mitm: Option<&MitmPlan>,
) -> (String, String, String, Vec<String>) {
    let upstream_url = build_proxy_url(&cfg.proxy_host, cfg.proxy_port);
    let proxy_url = match mitm {
        Some(m) => format!("http://127.0.0.1:{}", m.port),
        None => upstream_url,
    };
    let bypass = if app.bypass.trim().is_empty() {
        cfg.bypass.clone()
    } else {
        app.bypass.clone()
    };
    let no_proxy = bypass_to_no_proxy(&bypass);

    let mut args = split_args(&app.args);

    if app.chromium_args {
        let chromium_bypass = bypass_to_chromium(&bypass);
        if !args.iter().any(|a| a.starts_with("--proxy-server")) {
            args.push(format!("--proxy-server={}", proxy_url));
        }
        if !chromium_bypass.is_empty() && !args.iter().any(|a| a.starts_with("--proxy-bypass-list"))
        {
            args.push(format!("--proxy-bypass-list={}", chromium_bypass));
        }
        if !app.profile_dir.trim().is_empty() {
            let pd = PathBuf::from(app.profile_dir.trim());
            let _ = fs::create_dir_all(&pd);
            if !args.iter().any(|a| a.starts_with("--user-data-dir")) {
                args.push(format!("--user-data-dir={}", pd.display()));
            }
        }
    }
    if let Some(m) = mitm {
        if m.cdp_port > 0
            && !args
                .iter()
                .any(|a| a.starts_with("--remote-debugging-port"))
        {
            args.push(format!("--remote-debugging-port={}", m.cdp_port));
        }
    }
    (proxy_url, no_proxy, bypass, args)
}

fn launch_app(app: &AppEntry, cfg: &AppConfig) -> Result<String, String> {
    let mitm = resolve_mitm_plan(app, cfg);
    let result = launch_app_inner(app, cfg, mitm.as_ref());
    match result {
        Ok(mut msg) => {
            if let Some(plan) = &mitm {
                match ensure_zh_watch(plan) {
                    Ok(note) if !note.is_empty() => {
                        msg.push('，');
                        msg.push_str(&note);
                    }
                    Err(e) => {
                        msg.push_str("；中文界面注入未启动：");
                        msg.push_str(&e);
                    }
                    _ => {}
                }
            }
            Ok(msg)
        }
        Err(e) => Err(e),
    }
}

fn launch_app_inner(
    app: &AppEntry,
    cfg: &AppConfig,
    mitm: Option<&MitmPlan>,
) -> Result<String, String> {
    let path = Path::new(app.path.trim());
    if app.path.trim().is_empty() {
        return Err("程序路径为空，先点“自动发现地址”或手动选择。".into());
    }
    if !path.exists() {
        return Err(format!("找不到程序：{}", path.display()));
    }

    let (proxy_url, no_proxy, bypass, args) = resolve_launch_params(app, cfg, mitm);

    // 有 MITM 计划：先确保本地代理在跑（没起来就不继续启动应用，避免没拦截直接请求）。
    let mut mitm_note = String::new();
    if let Some(plan) = mitm {
        let note = ensure_mitm_proxy(plan)?;
        mitm_note.push('，');
        mitm_note.push_str(&note);
    }

    let mut cmd = if app.terminal {
        // 命令行工具（如 Claude Code）：用 cmd start 打开独立窗口运行，避免附着到启动器进程。
        let mut full = String::new();
        if path.display().to_string().contains(' ') {
            full.push('"');
            full.push_str(&path.display().to_string());
            full.push('"');
        } else {
            full.push_str(&path.display().to_string());
        }
        for a in &args {
            full.push(' ');
            if a.contains(' ') {
                full.push('"');
                full.push_str(a);
                full.push('"');
            } else {
                full.push_str(a);
            }
        }
        let mut c = Command::new("cmd.exe");
        c.args(["/c", "start", "", "cmd.exe", "/k", &full]);
        c
    } else {
        // Windows 脚本必须由命令解释器创建进程；exe 仍直接启动。
        let script = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"));
        if script {
            let mut c = Command::new("cmd.exe");
            c.arg("/c").arg(path).args(&args);
            c
        } else if !path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            return Err("该文件不是可执行程序，请选择 .exe、.bat 或 .cmd 文件。".into());
        } else {
            let mut c = Command::new(path);
            c.args(&args);
            c
        }
    };
    // Chromium 系程序默认单实例：已有实例在跑时，新进程只会把参数转交给旧实例然后退出，
    // 代理参数不会生效。勾选「启动前结束旧进程」时先清掉同路径的旧进程。
    if app.kill_existing {
        let pids = existing_pids_for(path);
        if !pids.is_empty() {
            let killed = kill_pids(&pids);
            if killed > 0 {
                // 给旧进程一点退出时间，避免 SingletonLock 还没释放
                std::thread::sleep(Duration::from_millis(800));
            }
        }
        if app.webview2_policy {
            if let Some(exe_name) = path.file_name().map(|s| s.to_string_lossy().to_string()) {
                let child = webview2_child_pids(&exe_name);
                if !child.is_empty() {
                    kill_pids(&child);
                    std::thread::sleep(Duration::from_millis(600));
                }
            }
        }
    }

    // WebView2 宿主：通过 HKLM 策略注入浏览器参数（必须在启动前写入，WebView2 只在创建环境时读一次）
    let mut policy_note = String::new();
    if app.webview2_policy {
        if let Some(exe_name) = path.file_name().map(|s| s.to_string_lossy().to_string()) {
            let chromium_bypass = bypass_to_chromium(&bypass);
            let mut browser_args = format!("--proxy-server={}", proxy_url);
            if !chromium_bypass.is_empty() {
                browser_args.push_str(&format!(" --proxy-bypass-list={}", chromium_bypass));
            }
            match set_webview2_policy(&exe_name, &browser_args) {
                Ok(()) => policy_note = format!("，WebView2 策略已写入（{}）", exe_name),
                Err(e) => {
                    return Err(format!(
                        "{}（WebView2 应用需要管理员权限写策略，请以管理员身份运行启动器）",
                        e
                    ))
                }
            }
        }
    }
    // 环境变量（大写 + 小写，兼容 Go / Rust / Electron 内部组件）
    apply_proxy_env(&mut cmd, &proxy_url, &no_proxy);

    // WindowsApps 下的 MSIX 程序：目录对其他账户可能不可读，切工作目录会触发 os error 5；
    // 这类程序也不需要切目录。
    let packaged = is_windowsapps_path(path);
    if let Some(parent) = path.parent() {
        if !packaged {
            cmd.current_dir(parent);
        }
    }

    let extra_note = format!("{}{}", mitm_note, policy_note);

    // 直接 CreateProcess：能继承代理环境变量，是首选；MSIX 程序只有在包对当前账户
    // 已注册且 ACL 允许时才成功，否则返回 os error 5。
    match cmd.spawn() {
        Ok(child) => {
            let mut msg = format!(
                "已启动 {} (PID {})，代理 {}",
                app.name,
                child.id(),
                proxy_url
            );
            if app.chromium_args && !app.profile_dir.trim().is_empty() {
                msg.push_str("，独立用户目录已启用");
            }
            msg.push_str(&extra_note);
            Ok(msg)
        }
        Err(e) if packaged && !app.terminal => {
            // 打包应用专用回退链：别名 → AppModel 激活 → Explorer 转交 → Shell。
            // 每一层都以“是否真的能看到新进程”为最终判据。
            let exe_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let before = pids_exe_name(&exe_name);
            let mut notes: Vec<String> = vec![format!("直接启动失败：{}", e)];

            // 1) 应用执行别名（%LOCALAPPDATA%\Microsoft\WindowsApps\<alias>）：
            //    由 AppModel 转发到实际 exe，不依赖 WindowsApps 目录的 ACL；环境变量可继承。
            if let Some(alias) = packaged_alias(path) {
                let mut ac = Command::new(&alias);
                ac.args(&args);
                apply_proxy_env(&mut ac, &proxy_url, &no_proxy);
                match ac.spawn() {
                    Ok(_) => {
                        if let Some(pid) = wait_for_new_pid(&exe_name, &before, 12) {
                            let mut msg = format!(
                                "已通过应用别名启动 {} (PID {})，代理 {}",
                                app.name, pid, proxy_url
                            );
                            msg.push_str(&extra_note);
                            return Ok(msg);
                        }
                        notes.push("应用别名已执行，但没看到新进程".into());
                    }
                    Err(e2) => notes.push(format!("应用别名失败：{}", e2)),
                }
            } else {
                notes.push("没有登记应用执行别名".into());
            }

            // 2) AppModel 激活（IApplicationActivationManager）：开始菜单同款启动路径。
            //    注意：这条路只把命令行参数交给应用，不继承代理环境变量。
            let aumid = packaged_aumid(path);
            if let Some(aumid) = &aumid {
                match activate_packaged_app(aumid, &args_to_line(&args)) {
                    Ok(pid) if pid != 0 => {
                        let mut msg =
                            format!("已激活 {} (PID {})，代理 {}", app.name, pid, proxy_url);
                        msg.push_str(&extra_note);
                        return Ok(msg);
                    }
                    Ok(_) => notes.push("AppModel 激活返回 PID 0".into()),
                    Err(err) => notes.push(format!("AppModel 激活失败：{}", err)),
                }
            }

            // 3) 把激活请求交给桌面上的 Explorer（非提权进程），由它激活打包应用。
            //    提权状态下直接 CreateProcess 访问 WindowsApps 常被拒绝，这条最可能绕过该限制。
            if let Some(aumid) = &aumid {
                let mut ex = Command::new("explorer.exe");
                ex.arg(format!("shell:AppsFolder\\{}", aumid));
                match ex.spawn() {
                    Ok(_) => {
                        if let Some(pid) = wait_for_new_pid(&exe_name, &before, 12) {
                            let mut msg = format!(
                                "已转交 Explorer 激活 {} (PID {})，代理 {}",
                                app.name, pid, proxy_url
                            );
                            msg.push_str(&extra_note);
                            return Ok(msg);
                        }
                        notes.push("已请求 Explorer 激活，但没看到新进程".into());
                    }
                    Err(e2) => notes.push(format!("Explorer 激活失败：{}", e2)),
                }
            }

            // 4) Shell 兜底（cmd start）。
            match spawn_via_shell(path, &args, &proxy_url, &no_proxy) {
                Ok(()) => {
                    if let Some(new_pid) = wait_for_new_pid(&exe_name, &before, 12) {
                        let mut msg = format!(
                            "已通过系统 Shell 启动 {} (PID {})，代理 {}",
                            app.name, new_pid, proxy_url
                        );
                        msg.push_str(&extra_note);
                        return Ok(msg);
                    }
                    Err(format!(
                        "各启动方式均未产生 {} 进程（{}）。请用 --check Codex 查看当前账户是否注册了该包；或以普通用户身份运行启动器。",
                        app.name,
                        notes.join("；")
                    ))
                }
                Err(e2) => Err(format!(
                    "启动失败（{}）；Shell 回退也失败：{}",
                    notes.join("；"),
                    e2
                )),
            }
        }
        Err(e) if e.raw_os_error() == Some(5) && !app.terminal => {
            // 非打包程序被拒绝访问：先不带工作目录重试一次（受限令牌下切到某些目录本身就会 EACCES）。
            let mut retry = Command::new(path);
            retry.args(&args);
            apply_proxy_env(&mut retry, &proxy_url, &no_proxy);
            if let Ok(child) = retry.spawn() {
                let mut msg = format!(
                    "已启动 {} (PID {})，代理 {}",
                    app.name,
                    child.id(),
                    proxy_url
                );
                msg.push_str(&extra_note);
                return Ok(msg);
            }
            match spawn_via_shell(path, &args, &proxy_url, &no_proxy) {
                Ok(()) => {
                    let mut msg = format!("已通过系统 Shell 启动 {}，代理 {}", app.name, proxy_url);
                    msg.push_str(&extra_note);
                    Ok(msg)
                }
                Err(e2) => Err(format!(
                    "启动失败：{}（{}）；Shell 回退也失败：{}",
                    e,
                    path.display(),
                    e2
                )),
            }
        }
        Err(e) => Err(format!("启动失败：{}（{}）", e, path.display())),
    }
}

fn run_powershell(script: &str) -> Option<String> {
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// 按 exe 文件名列出 PID（用于验证打包应用的启动是否真的产生了进程）。
fn pids_exe_name(name: &str) -> Vec<u32> {
    let safe = name.replace('\'', "''");
    let script = format!(
        "Get-CimInstance Win32_Process -Filter \"Name='{}'\" | ForEach-Object {{ $_.ProcessId }}",
        safe
    );
    match run_powershell(&script) {
        Some(s) => s
            .lines()
            .filter_map(|l| l.trim().parse::<u32>().ok())
            .collect(),
        None => Vec::new(),
    }
}

fn wait_for_new_pid(name: &str, before: &[u32], attempts: usize) -> Option<u32> {
    for i in 0..attempts {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(500));
        }
        for p in pids_exe_name(name) {
            if !before.contains(&p) {
                return Some(p);
            }
        }
    }
    None
}

/// `--check <名称>` 的诊断输出：给另一台机器上的排查用。
fn diagnose_app(app: &AppEntry) -> String {
    let path = Path::new(app.path.trim());
    let mut s = String::new();
    s.push_str(&format!("程序：{} ({})\n", app.name, app.path));
    s.push_str(&format!("路径存在：{}\n", path.exists()));
    let image = app_icons::load(path);
    s.push_str(&format!(
        "图标提取：{}\n",
        image
            .as_ref()
            .map(|im| format!("{}x{}", im.width(), im.height()))
            .unwrap_or_else(|| app_icons::last_error().unwrap_or_else(|| "使用占位图标".into()))
    ));
    let packaged = is_windowsapps_path(path);
    s.push_str(&format!("打包程序（WindowsApps）：{}\n", packaged));
    if packaged {
        s.push_str(&format!(
            "AUMID：{}\n",
            packaged_aumid(path).unwrap_or_else(|| "（未能解析）".into())
        ));
        s.push_str(&format!(
            "应用执行别名：{}\n",
            packaged_alias(path)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "（无）".into())
        ));
        if let Some(root) = packaged_root(path) {
            let dir = root
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let pkg = dir.split('_').next().unwrap_or("").to_string();
            let script = format!(
                "$p = Get-AppxPackage -Name '{}' | Sort-Object Version | Select-Object -Last 1; if ($p) {{ '已注册 ' + $p.Version + ' ' + $p.PackageFamilyName }} else {{ '未注册（当前用户不可见）' }}",
                pkg
            );
            s.push_str(&format!(
                "当前用户的包注册：{}\n",
                run_powershell(&script).unwrap_or_else(|| "（查询失败）".into())
            ));
        }
    }
    s.push_str(&format!(
        "当前用户：{}\n",
        std::env::var("USERNAME").unwrap_or_default()
    ));
    s
}

fn args_to_line(args: &[String]) -> String {
    let mut s = String::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        if a.is_empty() || a.contains(' ') || a.contains('\t') {
            s.push('"');
            s.push_str(a);
            s.push('"');
        } else {
            s.push_str(a);
        }
    }
    s
}

fn packaged_root(path: &Path) -> Option<PathBuf> {
    let mut cur = path;
    loop {
        let parent = cur.parent()?;
        if parent
            .file_name()
            .map(|n| n.eq_ignore_ascii_case("WindowsApps"))
            .unwrap_or(false)
        {
            return Some(cur.to_path_buf());
        }
        cur = parent;
    }
}

fn xml_attr(block: &str, name: &str) -> Option<String> {
    let pat = format!(" {}=\"", name);
    let start = block.find(&pat)? + pat.len();
    let end = block[start..].find('"')? + start;
    Some(block[start..end].to_string())
}

fn manifest_app_block(pkg_root: &Path, exe: &Path) -> Option<String> {
    let manifest = fs::read_to_string(pkg_root.join("AppxManifest.xml")).ok()?;
    let rel = exe
        .strip_prefix(pkg_root)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    let mut rest = manifest.as_str();
    while let Some(i) = rest.find("<Application ") {
        let seg = &rest[i..];
        let end = seg
            .find("</Application>")
            .map(|e| e + "</Application>".len())?;
        let block = &seg[..end];
        if let Some(exec) = xml_attr(block, "Executable") {
            if exec.replace('\\', "/").eq_ignore_ascii_case(&rel) {
                return Some(block.to_string());
            }
        }
        rest = &rest[i + 1..];
    }
    None
}

/// 由 exe 路径推导 MSIX 的 AUMID（PackageFamilyName!AppId）。
/// PackageFamilyName = {Name}_{PublisherId}，可从包目录名
/// `Name_Version_Arch_ResourceId_PublisherId` 直接拼出，不必查 Appx 注册表。
fn packaged_aumid(path: &Path) -> Option<String> {
    let root = packaged_root(path)?;
    let block = manifest_app_block(&root, path)?;
    let app_id = xml_attr(&block, "Id")?;
    let dir = root.file_name()?.to_string_lossy().to_string();
    let parts: Vec<&str> = dir.split('_').collect();
    if parts.len() < 2 {
        return None;
    }
    let pfn = format!("{}_{}", parts[0], parts[parts.len() - 1]);
    Some(format!("{}!{}", pfn, app_id))
}

/// 清单里为这个 exe 登记的应用执行别名（%LOCALAPPDATA%\Microsoft\WindowsApps\<alias>）。
fn packaged_alias(path: &Path) -> Option<PathBuf> {
    let root = packaged_root(path)?;
    let block = manifest_app_block(&root, path)?;
    let idx = block.find("ExecutionAlias")?;
    let alias = xml_attr(&block[idx..], "Alias")?;
    let base = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(base)
        .join("Microsoft")
        .join("WindowsApps")
        .join(alias);
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

#[cfg(windows)]
fn activate_packaged_app(aumid: &str, arguments: &str) -> Result<u32, String> {
    use std::ffi::c_void;
    use windows_sys::core::{GUID, HRESULT};
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::ApplicationActivationManager;

    #[repr(C)]
    struct Vtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        activate_application: unsafe extern "system" fn(
            *mut c_void,
            *const u16,
            *const u16,
            i32,
            *mut u32,
        ) -> HRESULT,
    }
    #[repr(C)]
    struct ActivationManager {
        vtbl: *const Vtbl,
    }

    unsafe {
        let hr_init = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        // S_OK(0) / S_FALSE(1) 需要配对 CoUninitialize；RPC_E_CHANGED_MODE 说明 COM 已初始化，不能反初始化。
        let uninit = hr_init == 0 || hr_init == 1;
        let iid = GUID::from_u128(0x2e941141_7f97_4756_ba1d_9decde894a3d);
        let mut p: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &ApplicationActivationManager,
            std::ptr::null_mut(),
            CLSCTX_LOCAL_SERVER,
            &iid,
            &mut p,
        );
        if hr < 0 || p.is_null() {
            if uninit {
                CoUninitialize();
            }
            return Err(format!(
                "创建应用激活管理器失败（HRESULT 0x{:08X}）",
                hr as u32
            ));
        }
        let mgr = p as *mut ActivationManager;
        let vtbl = &*(*mgr).vtbl;
        let wide_aumid: Vec<u16> = aumid.encode_utf16().chain(std::iter::once(0)).collect();
        let wide_args: Vec<u16> = arguments.encode_utf16().chain(std::iter::once(0)).collect();
        let mut pid: u32 = 0;
        let hr2 = (vtbl.activate_application)(
            mgr as *mut c_void,
            wide_aumid.as_ptr(),
            wide_args.as_ptr(),
            0,
            &mut pid,
        );
        (vtbl.release)(mgr as *mut c_void);
        if uninit {
            CoUninitialize();
        }
        if hr2 < 0 {
            return Err(format!(
                "ActivateApplication 失败（HRESULT 0x{:08X}）",
                hr2 as u32
            ));
        }
        Ok(pid)
    }
}

#[cfg(not(windows))]
fn activate_packaged_app(_aumid: &str, _arguments: &str) -> Result<u32, String> {
    Err("仅支持 Windows".into())
}

fn is_windowsapps_path(path: &Path) -> bool {
    path.to_string_lossy()
        .to_lowercase()
        .replace('/', "\\")
        .contains("\\program files\\windowsapps\\")
}

fn apply_proxy_env(cmd: &mut Command, proxy_url: &str, no_proxy: &str) {
    cmd.env("HTTP_PROXY", proxy_url);
    cmd.env("HTTPS_PROXY", proxy_url);
    cmd.env("ALL_PROXY", proxy_url);
    cmd.env("http_proxy", proxy_url);
    cmd.env("https_proxy", proxy_url);
    cmd.env("all_proxy", proxy_url);
    if !no_proxy.is_empty() {
        cmd.env("NO_PROXY", no_proxy);
        cmd.env("no_proxy", no_proxy);
    }
    // Electron 应用若带着这个变量会退化成纯 Node 进程，必须移除
    cmd.env_remove("ELECTRON_RUN_AS_NODE");
}

/// 通过 cmd `start`（ShellExecute）启动，用于 CreateProcess 被拒的场景。
fn spawn_via_shell(
    path: &Path,
    args: &[String],
    proxy_url: &str,
    no_proxy: &str,
) -> Result<(), String> {
    let mut c = Command::new("cmd.exe");
    c.args(["/c", "start", "", &path.display().to_string()]);
    c.args(args);
    apply_proxy_env(&mut c, proxy_url, no_proxy);
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// GUI
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    QuickLaunch,
    Settings,
}

const ACCENT: egui::Color32 = egui::Color32::from_rgb(54, 111, 235);
const INK: egui::Color32 = egui::Color32::from_rgb(31, 41, 55);
const MUTED: egui::Color32 = egui::Color32::from_rgb(113, 127, 149);
const BORDER: egui::Color32 = egui::Color32::from_rgb(227, 232, 240);

struct LauncherApp {
    cfg: AppConfig,
    log: Vec<String>,
    status: Vec<Option<(bool, String)>>,
    proxy_check: Option<(bool, String)>,
    dirty: bool,
    pending_launch: Option<usize>,
    pending_discover: Option<usize>,
    page: Page,
    focus_app: Option<usize>,
    icon_paths: Vec<String>,
    icons: BTreeMap<String, Option<egui::TextureHandle>>,
    /// 损坏配置时保留原文件，直到用户确认以新配置覆盖。
    config_error: Option<String>,
    /// 配置页失败后保留，便于用户在页面内看到原因。
    save_error: Option<String>,
}

impl LauncherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_cjk_font(&cc.egui_ctx);
        let (mut cfg, config_error) = match load_config() {
            Ok(cfg) => (cfg, None),
            Err(e) => (AppConfig::default(), Some(e)),
        };
        if cfg.apps.is_empty() {
            cfg.apps = default_apps();
        }
        // 老配置补齐后来新增的内置条目。
        for d in default_apps() {
            let exists = cfg
                .apps
                .iter()
                .any(|a| a.name.eq_ignore_ascii_case(&d.name));
            if !exists
                && matches!(
                    d.name.as_str(),
                    "Muse" | "Telegram" | "Claude Code" | "Orca" | "t3code"
                )
            {
                cfg.apps.push(d);
            }
        }
        // 启动时对空路径做一次自动发现
        for app in cfg.apps.iter_mut() {
            if app.path.trim().is_empty() {
                if let Some(p) = discover_by_name(&app.name) {
                    app.path = p.display().to_string();
                }
            }
        }
        let n = cfg.apps.len();
        Self {
            cfg,
            log: Vec::new(),
            status: vec![None; n],
            proxy_check: None,
            dirty: false,
            pending_launch: None,
            pending_discover: None,
            page: Page::QuickLaunch,
            focus_app: None,
            icon_paths: Vec::new(),
            icons: BTreeMap::new(),
            config_error,
            save_error: None,
        }
    }

    fn push_log(&mut self, msg: impl Into<String>) {
        let line = format!("[{}] {}", timestamp(), msg.into());
        self.log.push(line);
        if self.log.len() > 300 {
            let drop = self.log.len() - 300;
            self.log.drain(0..drop);
        }
    }

    fn discover_all(&mut self) {
        let mut hits = 0usize;
        for (i, app) in self.cfg.apps.iter_mut().enumerate() {
            if let Some(p) = discover_by_name(&app.name) {
                app.path = p.display().to_string();
                hits += 1;
                self.log.push(format!(
                    "[{}] 发现 {} → {}",
                    timestamp(),
                    app.name,
                    app.path
                ));
            } else {
                self.log.push(format!(
                    "[{}] 未找到 {}，请手动选择路径。",
                    timestamp(),
                    app.name
                ));
            }
            let _ = i;
        }
        self.dirty = true;
        self.log.push(format!(
            "[{}] 自动发现完成，共命中 {} 个程序。",
            timestamp(),
            hits
        ));
    }

    fn test_proxy(&mut self) {
        let host = self.cfg.proxy_host.clone();
        let port = self.cfg.proxy_port;
        let ok = port_reachable(&host, port);
        if ok {
            let msg = format!("代理 {}:{} 端口可达", host, port);
            self.proxy_check = Some((true, msg.clone()));
            self.push_log(msg);
        } else {
            let msg = format!(
                "代理 {}:{} 端口不可达（代理软件没开，或端口不对）",
                host, port
            );
            self.proxy_check = Some((false, msg.clone()));
            self.push_log(msg);
        }
    }

    /// 按路径缓存图标；只读文件不存在等错误按无图标处理，避免每帧重复读盘。
    fn icon(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if path.trim().is_empty() {
            return None;
        }
        if !self.icons.contains_key(path) {
            let image = app_icons::load(Path::new(path.trim()));
            self.icons.insert(
                path.to_string(),
                image.map(|image| ctx.load_texture(path, image, egui::TextureOptions::LINEAR)),
            );
        }
        self.icons.get(path).cloned().flatten()
    }

    /// 未配置项目通过此入口切换到配置页并展开对应高级设置。
    fn configure(&mut self, index: usize) {
        self.page = Page::Settings;
        self.focus_app = Some(index);
    }

    fn launch(&mut self, idx: usize) {
        if idx >= self.cfg.apps.len() {
            return;
        }
        // 检查同名的已有进程（Chrome 这类单实例程序会忽略新参数）
        let app = self.cfg.apps[idx].clone();
        let result = launch_app(&app, &self.cfg);
        match result {
            Ok(msg) => {
                self.status[idx] = Some((true, msg.clone()));
                self.push_log(msg);
            }
            Err(e) => {
                self.status[idx] = Some((false, e.clone()));
                self.push_log(e);
            }
        }
        self.persist_changes();
    }

    /// 保存成功后才清除修改标记；失败必须留在界面上，不能伪装成功。
    fn persist_changes(&mut self) {
        match save_config(&self.cfg) {
            Ok(()) => {
                self.dirty = false;
                self.save_error = None;
            }
            Err(e) => self.save_error = Some(e),
        }
    }
}

fn install_cjk_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
    ];
    for c in candidates {
        if let Ok(bytes) = fs::read(c) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = 0; // ttc 取第一个字体
            fonts.font_data.insert("cjk".to_owned(), Arc::new(data));
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "cjk".to_owned());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--discover") {
        let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
        out.insert(
            "antigravity".into(),
            discover_antigravity().map(|p| p.display().to_string()),
        );
        out.insert(
            "codex".into(),
            discover_codex().map(|p| p.display().to_string()),
        );
        out.insert(
            "chrome".into(),
            discover_chrome().map(|p| p.display().to_string()),
        );
        out.insert(
            "muse".into(),
            discover_muse().map(|p| p.display().to_string()),
        );
        out.insert(
            "telegram".into(),
            discover_telegram().map(|p| p.display().to_string()),
        );
        out.insert(
            "orca".into(),
            discover_orca().map(|p| p.display().to_string()),
        );
        out.insert(
            "t3code".into(),
            discover_t3code().map(|p| p.display().to_string()),
        );
        out.insert(
            "claude".into(),
            discover_claude().map(|p| p.display().to_string()),
        );
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
        return;
    }

    // 诊断：proxy-launcher.exe --check <名称或序号>
    if let Some(pos) = args.iter().position(|a| a == "--check") {
        let cfg = load_config().unwrap_or_else(|e| {
            eprintln!("{}；本次使用默认配置。", e);
            AppConfig::default()
        });
        let key = args.get(pos + 1).cloned().unwrap_or_default();
        let target = if let Ok(idx) = key.parse::<usize>() {
            cfg.apps.get(idx)
        } else {
            cfg.apps
                .iter()
                .find(|a| a.name.to_lowercase().contains(&key.to_lowercase()) && !key.is_empty())
        };
        match target {
            Some(app) => println!("{}", diagnose_app(app)),
            None => {
                eprintln!("配置里找不到程序：{}", key);
                std::process::exit(1);
            }
        }
        return;
    }

    // 命令行启动：proxy-launcher.exe --launch <名称或序号>
    if let Some(pos) = args.iter().position(|a| a == "--launch") {
        let cfg = load_config().unwrap_or_else(|e| {
            eprintln!("{}；本次使用默认配置。", e);
            AppConfig::default()
        });
        let key = args.get(pos + 1).cloned().unwrap_or_default();
        let target = if let Ok(idx) = key.parse::<usize>() {
            cfg.apps.get(idx)
        } else {
            cfg.apps
                .iter()
                .find(|a| a.name.to_lowercase().contains(&key.to_lowercase()) && !key.is_empty())
        };
        match target {
            Some(app) => match launch_app(app, &cfg) {
                Ok(msg) => println!("{}", msg),
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            },
            None => {
                eprintln!("配置里找不到程序：{}", key);
                std::process::exit(1);
            }
        }
        return;
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1060.0, 700.0])
            .with_min_inner_size([860.0, 520.0])
            .with_title(APP_TITLE)
            .with_icon(egui::IconData {
                rgba: icon_data::ICON_RGBA.to_vec(),
                width: icon_data::ICON_SIZE,
                height: icon_data::ICON_SIZE,
            }),
        ..Default::default()
    };
    let _ = eframe::run_native(
        APP_TITLE,
        options,
        Box::new(|cc| Ok(Box::new(LauncherApp::new(cc)))),
    );
}
