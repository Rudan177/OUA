# OUA — OOOInterface 更新助手（Tauri v2 重构版，工程目录 OUAX）

按照 WRITERII 的技术路线，把基于 Electron 的 OUA 重构为 **Tauri v2 壳 + 系统 WebView + 原生 Rust 后端**：
前端仍使用原生 HTML / CSS / JavaScript，界面与交互保持原样；运行时不再打包 Chromium / Node，
安装包显著变小、启动与切换更流畅，适配 **Windows 与 Linux**。

## 与 Electron 版的功能对照

| 功能 | 实现位置 | 说明 |
| --- | --- | --- |
| 更新面板 / 分支切换 / 首次安装 | `src/js/updatePage.js` + `src-tauri/src/update.rs` | 与旧版相同的 ZIP 下载解压流程与提示文案 |
| 本地 ZIP 导入 / 拖放 ZIP | `src-tauri/src/zip.rs` + `tauriBridge.js` | Rust 原生解压（stored / deflate），校验 `images`、`main`、`manifest.json` |
| 通知列表 | `notification.rs` | GitHub Pages JSON，数字键倒序 |
| 关于 / OUA 自更新 | `self_update.rs` | 读取 README 下载链接，按安装版/免安装版自动挑选，下载到系统下载目录 |
| 系统代理 / 手动代理 | `network.rs` | 环境变量、Windows 注册表、应用内手动代理；HTTPS 请求与下载由系统 `curl` 完成 |
| 托盘 | `tray.rs` | 显示窗口、开机自启、最小化到托盘、轻量模式（Windows / Linux）、热键、自动更新、切换通道、退出 |
| 全局热键 | `hotkey.rs` | 使用 `tauri-plugin-global-shortcut`，兼容 `Ctrl+Shift+O` 等 Electron 写法 |
| 开机自启 | `app_service.rs` | Windows 写 HKCU Run；Linux 写 `~/.config/autostart/oua.desktop` |
| 最小化到托盘 / 轻量模式 | `lib.rs` 窗口关闭事件 | Windows 与 Linux 均支持：关闭窗口后隐藏驻留后台，托盘/热键/再次运行可重新显示或退出 |
| 可访问性 HTTP API | `http_server.rs` | 静态页面 + `/api/invoke/*` + `/api/upload` + `/api/events` SSE + OOOInterface 专用接口 |
| 恢复出厂 / 重启 / 一键卸载 | `dispatch.rs` + `app_service.rs` | 清理用户数据、安装目录并重启或退出 |
| CLI（`oua update/upgrade/load/...`） | `cli.rs` | 与旧版命令、输出文案、退出码保持一致；Linux 二进制即 `oua`，Windows 安装后写入 `bin\oua.cmd` |

## 架构

```
src/                        前端（原生 HTML/CSS/JS，与 Electron 版同一套界面）
├── index.html
├── css/                    原样式未改
└── js/
    ├── tauriBridge.js      ★ 桌面桥：window.__TAURI__.core.invoke('api_call') + Tauri 事件
    ├── apiBridge.js        浏览器桥：可访问性 HTTP 页面用 fetch + SSE（Tauri 下自动跳过）
    ├── theme.js / dialog.js / ui.js / progress.js / uninstallFlow.js
    ├── updatePage.js / notificationPage.js / settingsPage.js / aboutPage.js / app.js
    └── version.js
src-tauri/                  桌面壳（Rust）
├── src/lib.rs              入口、单实例、窗口显示/关闭策略、配置监听、自动更新
├── src/dispatch.rs         channel → 后端服务分发（与旧 IPC 一一对应）
├── src/config.rs           配置读写（兼容旧 config.json 字段与存储路径）
├── src/network.rs          curl HTTPS 请求 / 下载进度 / 代理检测
├── src/update.rs           GitHub 分支 ZIP 下载与解压安装
├── src/zip.rs              ZIP 解析解压（flate2）
├── src/self_update.rs      OUA 自更新
├── src/http_server.rs      可访问性 HTTP API + SSE + 静态页面
├── src/cli.rs              终端命令
├── src/tray.rs / hotkey.rs / app_service.rs / notification.rs / folder.rs / ...
├── installer/              Windows NSIS 钩子、Linux desktop 模板
├── capabilities/           Tauri ACL（仅 core:default）
└── tauri.conf.json
scripts/build.mjs           src/ → dist/
scripts/serve.mjs           开发用静态服务器
```

### 关键设计

1. **一套前端、两种运行形态**：桌面端由 `tauriBridge.js` 注入同构的 `window.electronAPI`；
   浏览器访问可访问性 HTTP 服务时由 `apiBridge.js` 用 `fetch + SSE` 构造同一接口，页面代码不感知差异。
2. **后端按 channel 分发**：`api_call` 一个 Tauri 命令承载旧版所有 IPC / HTTP API channel，
   参数与返回值结构保持一致，可访问性服务直接复用同一套 `dispatch`。
3. **重活不阻塞界面**：`api_call` 通过 `spawn_blocking` 执行网络/解压；进度经 Tauri 事件与 SSE 同时广播。
4. **零额外运行时**：不打包 Chromium / Node；HTTPS 交给系统 `curl`，ZIP 用纯 Rust `flate2`。
5. **数据目录兼容**：Windows `%APPDATA%\oua`，Linux `~/.config/oua`；配置字段与旧版一致（含 `cloudBranch`、
   `accessibility.token`、`selfUpdate`、`pendingUpdate` 等），可沿用旧配置文件。

## 开发与构建

环境要求：

- Node.js ≥ 18（仅构建脚本）
- Rust ≥ 1.77
- Linux 需 Tauri 系统依赖（Ubuntu / Debian）：
  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
      librsvg2-dev libxdo-dev libssl-dev patchelf build-essential \
      libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1 curl
  ```
- Windows 需 Microsoft C++ 生成工具与 WebView2（Win11 自带）

```bash
npm install

# 只调前端（浏览器）
npm run dev

# 桌面开发
npm run desktop:dev

# 单元测试（版本比较等）
npm run test:rust

# 打包
npm run package:linux     # deb + AppImage
npm run package:windows   # NSIS 安装包（需在 Windows 上执行）
```

产物位于 `src-tauri/target/release/bundle/{deb,appimage,nsis}/`。

## 相比 Electron 版的体验增强

- **多版本管理**：更新面板顶部可添加并切换多个安装目录（每个目录独立记录版本分支与本机版本号），支持从列表移除（不删除文件）。
- **新版更新面板**：当前版本 / 远程版本并列展示，通道切换为分段控件、分支改为卡片式选择，操作按钮重新设计。
- **启动与快捷键独立设置**：「开机自启动」「快捷键启动」从更新面板移至「设置 → 启动与快捷键」，与安装目录切换完全解耦。
- **可隐藏式侧栏**：主界面左右面板与设置弹窗左侧菜单均可收起/展开，并记住上次状态。
- **Linux 轻量模式**：关闭窗口后进程继续驻留后台（托盘、全局热键、可访问性 HTTP 服务与自动更新保持可用），不再只有 Windows 支持。
- **托盘快速切换通道**：托盘菜单新增「切换通道」子菜单，可直接切换 LTS / Release / Beta / Local，并在后台完成下载覆盖。
- **修复「系统操作」面板**：关闭并重启、恢复出厂设置按钮重新可用，并新增打开安装目录 / 配置目录 / 日志目录、清理临时文件与缓存。
- **代理连接测试**：可在代理设置中一键测试当前代理/直连是否可达 GitHub，并显示耗时或具体失败原因。
- **网络重试**：HTTPS 请求与下载增加连接失败自动重试，弱网环境更稳定。
- **配置/数据兼容**：可继续沿用旧版 `config.json` 与已有安装目录。

## 命令行

安装版在终端直接使用 `oua`；免安装/开发版可直接运行 `oua.exe <命令>` / `./oua <命令>`。
与旧版相同的指令：`update`、`upgrade`、`load`、`change branch|mode|dir`、`setting ...`、`delete`、`gateway ...`、`cli`。
