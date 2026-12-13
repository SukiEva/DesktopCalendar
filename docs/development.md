# 开发文档（Development Guide）

本文档面向参与 DesktopCalendar 开发、二次定制或构建打包的开发者。

---

## 1. 技术栈与目录结构

- **桌面容器与后端**：Tauri v2、Rust、SQLite（`rusqlite` bundled）、Axum（本机 REST + MCP Server）、Reqwest（`gzip` + `rustls-tls`）
- **前端界面**：Vue 3（`<script setup>` + TypeScript）、Tailwind CSS v4、Vite 6、Lucide Icons

```text
DesktopCalendar/
├── docs/                        # 架构、设计规范、用户/开发/特性文档与 ADR
├── src/                         # Vue 3 + TypeScript 前端
│   ├── api/tauri.ts             # Tauri invoke/event 封装 + 浏览器预览内存回退
│   ├── components/
│   │   ├── CalendarView.vue     # 月 / 周 / 日三视图与拖拽排期
│   │   ├── QuadrantView.vue     # 四象限视图（近期范围 + 单象限专注）
│   │   ├── ListView.vue         # 时间分组列表与分组胶囊筛选
│   │   ├── TodoEditorModal.vue  # 新建 / 编辑待办弹窗
│   │   ├── SourcesModal.vue     # 设置弹窗（常规/外观/提醒/日历订阅/AI与集成/关于）
│   │   ├── ToggleSwitch.vue     # 统一滑块开关组件
│   │   └── InfoTooltip.vue      # Teleport 防裁切悬浮提示组件
│   ├── data/icsPresets.ts       # 38 个内置公共节假日 ICS 预设（中英双语）
│   ├── i18n/index.ts            # zh-CN / en-US 国际化词典
│   ├── themes/presets.ts        # 15 套浅/深配色与玻璃对比度自适应变量
│   ├── types/domain.ts          # 前后端共享领域类型
│   └── utils/dragState.ts       # WebView 跨组件拖拽状态兜底
└── src-tauri/                   # Rust 后端与原生桌面集成
    ├── migrations/0001_init.sql # SQLite 初始化表结构
    ├── tauri.conf.json          # Tauri 窗口与打包配置（dragDropEnabled: false）
    └── src/
        ├── commands/mod.rs      # Tauri IPC 命令（CRUD、同步、导入、检查更新等）
        ├── db/mod.rs            # SQLite 持久化、自动迁移、会议自动完成与提醒
        ├── domain/mod.rs        # 领域模型与校验规则
        ├── platform/            # macOS / Windows 零轮询桌面嵌入实现
        ├── server/              # 127.0.0.1 Axum 服务（REST Push + Streamable HTTP MCP）
        └── sync/                # TodoSource trait、ICS 解析与 HTTP Pull 同步引擎
```

---

## 2. 环境准备与运行

### 依赖要求
- **Node.js** >= 20 & **pnpm** >= 9
- **Rust** 工具链（stable，macOS 可通过 `rustup` 或 `brew install rust` 安装；Windows 需安装 MSVC Build Tools 与 WebView2）

### 常用命令

```bash
# 安装前端依赖
pnpm install

# 启动完整桌面应用（Vite 热更新 + Rust 后端监听编译）
pnpm tauri dev

# 仅启动前端浏览器预览（http://localhost:1420，自动使用内存示例数据）
pnpm dev

# 前端 TypeScript 类型检查 + 生产构建
pnpm build

# 运行 Rust 全部单元测试与本机服务 E2E 测试
cd src-tauri && cargo test

# 打包当前平台安装包（macOS .dmg，Windows NSIS .exe，Linux .AppImage）
pnpm tauri build
```

### 本地数据存储位置
- **macOS**：`~/Library/Application Support/com.desktopcalendar.app/data.db`
- **Windows（安装版）**：`%APPDATA%\com.desktopcalendar.app\data.db`
- **Windows（便携版）**：当可执行文件同级目录存在 `portable.flag` 时，数据自动保存在同级 `data\data.db`

---

## 3. 核心架构约束

开发新功能前，请先阅读以下设计文档：
- **设计语言规范**：[docs/design-system.md](design-system.md)（所有布尔开关必须使用 `ToggleSwitch.vue`，设置弹窗固定 `680×500px`，禁止硬编码主题色）。
- **数据模型**：[docs/data-model.md](data-model.md)（唯一 `todos` 实体、三种排期形态、单向同步字段归属）。
- **接口契约**：[docs/api-contracts.md](api-contracts.md)（Tauri IPC、HTTP Pull、Local Push 与 MCP 协议）。
- **WebView 拖拽注意**：`tauri.conf.json` 中必须保持 `"dragDropEnabled": false`，避免 Tauri v2 拦截 macOS WKWebView 的 HTML5 拖拽事件；前端统一通过 `src/utils/dragState.ts` 读写拖拽 ID。

---

## 4. 常见扩展指南

### 新增主题配色
1. 在 `src/themes/presets.ts` 的 `THEME_PRESETS` 中调用 `makePreset(...)`，补充 `id`、`name`（中文）、`nameEn`（英文）、`group`（`'light' | 'dark'`）与调色板。
2. 后端 `src-tauri/src/commands/mod.rs` 的 `is_valid_theme_id` 支持任意合法主题 ID（字母/数字/连字符），无需额外修改。

### 新增或修改界面文案
1. 在 `src/i18n/index.ts` 中同步维护 `zh-CN` 与 `en-US` 两个词典。
2. 遵循去技术化原则：用户界面与 `InfoTooltip` 均使用自然语言，不暴露内部术语。

### 新增 Tauri IPC 命令
1. 在 `src-tauri/src/commands/mod.rs` 中编写 `#[tauri::command]` 函数，并在 `src-tauri/src/lib.rs` 的 `tauri::generate_handler![]` 中注册。
2. 在 `src/api/tauri.ts` 中补充对应封装与浏览器预览回退实现。

---

## 5. 发布与 CI

- 仓库配置了 GitHub Actions（`.github/workflows/`）：
  - 每次 push / PR 自动执行 `pnpm build` 与 `cargo test`。
  - 推送形如 `v0.2.0` 的语义化 Tag 时自动触发全平台构建并上传至 GitHub Releases（macOS Universal `.dmg`、Windows NSIS `.exe` + 便携版 `.zip`、Linux `.AppImage`），客户端「设置 → 关于 → 检查更新」会自动识别新版本。
- 提交信息请遵循 **Conventional Commits**（如 `feat(calendar): ...`、`fix(dnd): ...`、`docs(design): ...`）。
