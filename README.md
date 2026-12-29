# Proxy Launcher

一个轻量的 Windows 代理启动工作台。以图标快速启动常用应用，并将代理环境限制在目标程序及其子进程中，不修改系统代理设置。

## 功能

- **快速启动**：大图标网格展示真实 exe 图标，单击启动；脚本与无图标程序使用字母图标。
- **清晰配置**：独立配置页，代理地址、绕过列表、自动发现和运行日志集中管理。
- **按需设置**：附加参数、独立用户目录、Chromium 参数、WebView2 策略、终端窗口等高级设置默认折叠。
- **未配置引导**：点击未配置图标可直达对应配置卡片。
- **内置条目**：Antigravity、Codex、Chrome、Muse、Telegram、Orca、t3code、Claude Code，也可添加其他程序。
- **Antigravity 专用链路**：支持已有 `ag-fix` 目录的本地 MITM 与中文注入；相关脚本需自行准备。

![Proxy Launcher 快速启动工作台](docs/quick-launch.png)

## 使用

1. 运行 `proxy-launcher.exe`，进入「配置」设置代理地址和端口。
2. 点击「自动发现」，或逐项「浏览…」选择程序。
3. 点击「保存配置」，回到「快速启动」，点击图标运行。
4. 程序拉起的子进程会继承代理环境；`.bat` / `.cmd` 和打包应用采用兼容的系统 Shell 启动。

首次使用建议先在配置页测试代理端口。Orca 和 t3code 若未被自动发现，手动选择对应 exe 即可。

配置保存在当前 Windows 用户的 `%APPDATA%\ProxyLauncher\config.json`，不包含在发行包或源码仓库中。

## 从源码构建

需要 Windows 10/11 x64、Rust stable（MSVC）和 Visual Studio C++ 构建工具。

```powershell
cargo build --release
# 产物：target\release\proxy-launcher.exe
```

不需要 Python、Node.js 或 WebView 运行时即可使用基本启动功能。Antigravity 的 MITM 与中文注入例外，按对应高级设置提供解释器及脚本。

### 命令行检查

```powershell
proxy-launcher.exe --discover
proxy-launcher.exe --check Antigravity
proxy-launcher.exe --launch Antigravity
```

## 技术

Rust 2021 · eframe/egui 0.31 · 原生 Windows exe 图标提取 · serde JSON 配置。

## License

MIT，见 [LICENSE](LICENSE)。
