# ADR-0003：零轮询原生「桌面嵌入」窗口方案（支持一键浮起）

- 状态：已接受
- 日期：2026-12-12

## 背景
「桌面日历」的核心体验是像挂件一样常驻在桌面上，不遮挡工作窗口，也不占据任务栏 / Dock / 切换列表，同时又能直接点击和中文输入来创建待办。

参考项目 `mini-todo` v2 的窗口管理写了约 2,200 行代码，核心痛点是贴边自动隐藏带来的 200ms 轮询线程，以及 Windows 下对抗 `tao` 样式冲刷的补丁；而且它的 `owner=Progman` 方案在 Win10 / Win11 ≤23H2 按 `Win+D` 时仍会被 `WorkerW` 盖住。另外，壁纸底层插件（如 `tauri-plugin-desktop-underlay`）和系统原生小组件（WidgetKit / Win11 Widgets）均无法在桌面上支持直接点击与中文 IME 输入。

## 决策
采用单主窗口 + 系统托盘架构，提供两种窗口模式，**不做贴边自动隐藏、不做多窗口拆分**：
1. **桌面嵌入模式（默认）**：贴在桌面图标之上、普通窗口之下，不在 Dock / 任务栏 / `Alt+Tab` 中出现，且支持正常鼠标点击与中文输入法。
   - **macOS（`platform/macos.rs`，约 45 行 `objc2`）**：`LSUIElement = true` + `ActivationPolicy::Accessory`；原生 `NSWindow` 设置 `level = kCGDesktopIconWindowLevel + 1`，`collectionBehavior = CanJoinAllSpaces | Stationary | IgnoresCycle | FullScreenNone`，`setCanHide(false)`。
   - **Windows（`platform/windows.rs`，约 175 行 `windows` crate）**：不 `SetParent`（避免破坏 WebView2 中文 IME 与多屏 DPI），也不加 `WS_EX_NOACTIVATE`。借鉴 Rainmeter 模型：用 `SetWindowSubclass` 拦截 `WM_WINDOWPOSCHANGING`（追加 `SWP_NOZORDER` 保证点击打字不上浮）和 `WM_STYLECHANGING`（锁死 `WS_EX_TOOLWINDOW & !WS_EX_APPWINDOW` 免疫 `tao` 冲刷），再用 `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` 配合底部哨兵窗兼容 Win10 / Win11 ≤23H2（`WorkerW`）与 Win11 24H2+（`Progman`）的 `Win+D`，并开启 `DWMWA_EXCLUDED_FROM_PEEK`。
2. **浮起置顶模式**：通过标题栏或托盘菜单一键切换，方便全屏工作时临时唤出并置顶操作，用完再钉回桌面。

## 后果
- 双平台平台代码合计约 220 行，零轮询，CPU 空闲占用极低，中文输入法完全可用。
- Windows 侧依赖桌面窗口宿主行为（Win10/Win11 24H2 已覆盖），未来若微软再次大改 Explorer 桌面架构，只需在 `platform/windows.rs` 局部适配。
- macOS 采用 `Accessory` 策略后没有顶部应用菜单栏与 Dock 图标，设置与退出入口必须通过窗口 UI 和托盘菜单提供。
