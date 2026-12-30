<div align="center">

# DesktopCalendar（桌面日历）

**面向 macOS、Windows 与 Linux 的极简桌面四象限待办与日历应用**

[![Website](https://img.shields.io/badge/Website-calendar.sukiu.top-D97757?style=flat)](https://calendar.sukiu.top/)
[![Docs](https://img.shields.io/badge/Docs-Online-5B8A72?style=flat)](https://calendar.sukiu.top/docs/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg)](https://github.com/SukiEva/DesktopCalendar/releases)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-FFC131?logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Vue 3](https://img.shields.io/badge/Vue-3-4FC08D?logo=vue.js&logoColor=white)](https://vuejs.org/)

[官方网站](https://calendar.sukiu.top/) · [在线文档中心](https://calendar.sukiu.top/docs/) · [用户指南](https://calendar.sukiu.top/docs/#user-guide) · [插件开发指南](https://calendar.sukiu.top/docs/#plugin-development) · [MCP 接口契约](https://calendar.sukiu.top/docs/#api-contracts) · [下载发行版](https://github.com/SukiEva/DesktopCalendar/releases)

</div>

---

## 简介

**DesktopCalendar（桌面日历）** 基于 **Tauri v2 + Rust + Vue 3 + Tailwind CSS** 构建，追求克制、纯粹的桌面效率体验：

- 系统围绕唯一的 **待办（Todo）** 实体设计，自然打通 **四象限**、**时间分组列表** 与 **月 / 周 / 日三视图日历**；
- 默认以零轮询原生方案贴合在桌面层，不占 Dock / 任务栏，点击即写，快捷键一键浮起；
- 内置 38 个国家/地区公共节假日、ICS/JSON 订阅、本地文件导入与 **QuickJS 数据源插件系统**（快速接入公司内网会议/OA 接口），并提供 **本机 MCP 服务** 直连 Claude / Cursor / Codex 等 AI 助手。

---

## 界面预览

| 浅色模式 · 四象限 + 月视图 | 深色模式 · 分组列表 + 日视图 |
| :---: | :---: |
| ![浅色模式四象限与月视图](docs/screenshots/light-quadrant-month.png) | ![深色模式分组列表与日视图](docs/screenshots/dark-list-day.png) |

<p align="center">
  <img src="docs/screenshots/settings-themes.png" alt="设置与 15 套浅/深配色主题" width="76%" />
</p>

---

## 核心特性

- **四象限 + 分组列表 + 月/周/日三视图**
  - 左栏在 **四象限**（近期范围 / 单象限专注放大 / 跨象限拖动）与 **时间分组列表**（近期 / 今天 / 已过期 / 明天 / 未来 7 天 / 更晚 / 无排期）间切换，顶部支持 `⌘/Ctrl + F` 实时搜索与类型/来源筛选。
  - 右栏常驻 **月 / 周 / 日历**，支持跨天连续日程条、拖拽框选时段新建会议、跨栏拖拽排期以及日程关联链接一键打开。
- **会议自动完成 & 原生桌面提醒**
  - 区分「任务」与「会议」：会议到达结束时间后一次性自动勾选完成（支持随时手动取消且不重复勾回）；定时排期发送系统原生提醒，启动时不补发历史提醒。
- **零轮询原生桌面嵌入**
  - 默认嵌入桌面层并隐藏任务栏图标，支持托盘菜单与全局快捷键（默认 `Cmd/Ctrl + Shift + D`）一键切换「嵌入桌面 / 浮起置顶」，支持位置锁定、开机自启与自适应玻璃透明度。
- **日历订阅、本地导入 & Outlook 本机同步**
  - 内置开源中国法定节假日（含调休）及 37 个 Apple iCloud 地区公共假期，一键订阅；
  - 支持自定义 **ICS / `.hol` 订阅**（Outlook / Apple / Google 日历）、**标准 JSON 接口**、**本地 `.ics` / `.hol` / `.json` 文件导入**，以及 **Windows Classic Outlook 本地日历同步**；
  - 每个来源支持行内重命名、独立开关「自动同步」与「在待办显示」；单向同步绝不覆盖本地优先级、备注、提醒和完成状态。
- **15 套 Code Agent 主题、系统字体 & 中英文国际化**
  - 独立配置浅色（6 套）与深色（9 套）配色（Claude / Codex / GitHub / Cursor / Linear / Vercel / Windsurf / Gemini / Raycast 风格），支持搜索系统已安装字体与字号调节，低透明度下自动补偿文字对比度；
  - 完整支持 **中文 / English** 界面切换，内置托盘单击唤起/右键自启菜单及基于 GitHub Releases 的检查更新。
- **单向数据源插件系统（QuickJS 沙箱）**
  - 内嵌轻量 JS 引擎，无需本机安装 Node/Python，通过 `manifest.json` + ES Module 脚本即可把公司内网会议、OA、工单平台等接口接入桌面日历并自动同步；
  - 支持 `.zip` 导入与本地目录热加载、声明式 `configSchema` 动态表单、域名白名单、系统 CA / 自签 HTTPS 适配、凭据自动脱敏，以及不写库的 **Dry-run 试跑预览与运行日志**（详见 [插件开发指南](https://calendar.sukiu.top/docs/#plugin-development)）。
- **内置本机 MCP 与 REST 集成**
  - 默认关闭，开启后仅监听 `127.0.0.1` 并启用访问密钥鉴权；支持 **MCP Streamable HTTP (`2025-03-26`)**（8 个 Tools + 3 个实时 Resources）与本机 HTTP 推送，AI 操作实时同步刷新桌面界面。

---

## 快速开始

### 1. 下载安装
前往 [官方网站下载页](https://calendar.sukiu.top/#download) 或 [GitHub Releases](https://github.com/SukiEva/DesktopCalendar/releases) 下载对应平台版本：
- **macOS**：Universal `.dmg` 安装包（同时支持 Apple Silicon 与 Intel）
- **Windows 安装版**：NSIS `.exe` 安装程序
- **Windows 便携版**：`DesktopCalendar_<version>_x64_portable.zip`（解压即用，内置 `portable.flag`，数据保存在程序同级 `data/data.db`）
- **Linux**：`.AppImage`

### 2. 本地开发

环境要求：**Node.js >= 20**、**pnpm**、**Rust (stable)**。

```bash
# 克隆仓库并安装依赖
git clone https://github.com/SukiEva/DesktopCalendar.git
cd DesktopCalendar
pnpm install

# 启动完整 Tauri 桌面端开发模式
pnpm tauri dev

# 或仅启动浏览器预览模式（内置内存示例数据）
pnpm dev

# 前端类型检查与生产构建
pnpm build

# 运行 Rust 单元测试与本机服务 E2E 测试
cd src-tauri && cargo test

# 构建当前平台安装包
pnpm tauri build
```

---

## AI 助手接入（MCP）

在应用 **设置 → AI 与集成** 中开启本机连接服务并复制访问密钥，即可接入支持 Streamable HTTP MCP 的客户端：

```json
{
  "mcpServers": {
    "desktop-calendar": {
      "url": "http://127.0.0.1:17890/mcp",
      "headers": {
        "Authorization": "Bearer <your-access-key>"
      }
    }
  }
}
```

**Claude Code 一键添加：**

```bash
claude mcp add --transport http desktop-calendar http://127.0.0.1:17890/mcp \
  --header "Authorization: Bearer <your-access-key>"
```

- **内置 Tools（8 个）**：`list_todos`、`get_today_agenda`、`create_todo`、`update_todo`、`complete_todo`、`delete_todo`、`list_sources`、`push_external_items`
- **内置 Resources（3 个）**：`calendar://todos/today`、`calendar://todos/active`、`calendar://todos/quadrants`

> 自定义标准 JSON 拉取与本机 HTTP 推送的完整请求示例请参阅 [在线接口契约文档](https://calendar.sukiu.top/docs/#api-contracts)（源文件：[docs/api-contracts.md](docs/api-contracts.md)）。

---

## PecoFence 桌面围栏集成（Windows）

如果你在 Windows 上使用 [PecoFence](https://github.com/DayuanJiang/PecoFence)（需 `0.5.6+`），可以直接将完整的桌面日历界面（月历、四象限、待办列表、拖拽、日历源与主题）嵌入到 PecoFence 围栏中运行：

1. 安装或解压 Windows 版 **桌面日历**（安装包与便携版均已内置 `pecofence-plugin/` 插件目录）；
2. 打开桌面日历 **设置 → AI 与集成**，开启 **本机连接服务**（保持默认端口 `17890`）并复制访问密钥；
3. （推荐）在 **设置 → 通用** 中开启 **启动时静默最小化到托盘**，让桌面日历仅在后台负责数据同步、提醒与本机服务，界面完全交由 PecoFence 围栏承载；
4. 在桌面日历 **设置 → AI 与集成** 中点击 **打开插件目录** 获取路径，然后打开 PecoFence **设置 → 小工具 → 加载本地插件…** 选择该 `pecofence-plugin` 目录；
5. 右键该围栏 → **插件设置**，粘贴上方复制的访问密钥即可使用。

> 源码开发时可运行 `pnpm build:pecofence` 在仓库根目录生成 `dist-pecofence/` 插件目录供 PecoFence 本地加载测试。

---

## 文档索引

所有文档均已托管于 **[在线文档中心](https://calendar.sukiu.top/docs/)**（支持暗/亮主题、右侧目录导航与代码块一键复制），也可直接阅读仓库 Markdown 源文件：

| 文档 | 在线阅读 | 说明 |
| --- | --- | --- |
| [用户使用指南](docs/user-guide.md) | [在线阅读](https://calendar.sukiu.top/docs/#user-guide) | 日常操作、视图交互、日历订阅、本地导入、主题与 AI 接入教程 |
| [功能特性 Spec](docs/feature-spec.md) | [在线阅读](https://calendar.sukiu.top/docs/#feature-spec) | 当前版本完整功能规格与行为约束 |
| [开发文档](docs/development.md) | [在线阅读](https://calendar.sukiu.top/docs/#development) | 项目结构、本地开发、测试构建、扩展指南与发布流程 |
| [插件开发指南](docs/plugin-development.md) | [在线阅读](https://calendar.sukiu.top/docs/#plugin-development) | QuickJS 沙箱插件开发教程、Manifest 规范、ctx API 与内网会议示例 |
| [插件架构与契约](docs/plugin-system-spec.md) | [在线阅读](https://calendar.sukiu.top/docs/#plugin-system-spec) | 插件系统完整接口契约、SQLite 迁移、脱敏边界与实现设计 |
| [设计语言规范](docs/design-system.md) | [在线阅读](https://calendar.sukiu.top/docs/#design-system) | 色彩 Token、圆角层级、滑块开关、按钮体系与弹窗规范 |
| [数据模型与 Schema](docs/data-model.md) | [在线阅读](https://calendar.sukiu.top/docs/#data-model) | SQLite 表结构、迁移与字段归属规则 |
| [接口契约](docs/api-contracts.md) | [在线阅读](https://calendar.sukiu.top/docs/#api-contracts) | Tauri IPC、TodoSource Trait、HTTP Pull / Push 与 MCP 契约 |
| [领域术语表](CONTEXT.md) | [在线阅读](https://calendar.sukiu.top/docs/#context) | 核心领域概念与命名约定 |

---

## 参与贡献

欢迎提交 Issue 反馈问题或建议，也欢迎提 Pull Request 参与共建：
1. 提交前请阅读 [开发文档](docs/development.md) 与 [设计语言规范](docs/design-system.md)；
2. 确保 `pnpm build` 与 `cd src-tauri && cargo test` 全部通过；
3. Commit 信息请遵循 Conventional Commits 规范。

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
