# DesktopCalendar

一款面向 macOS 与 Windows 的极简桌面日历与待办应用，基于 **Tauri v2 + Rust + Vue 3 + Tailwind CSS** 构建。

设计追求功能纯粹：系统只有唯一的**待办（Todo）**实体，提供**四象限**、**时间分组列表**与**月/周日历**三种视图，采用零轮询原生方案默认嵌入桌面层，并内置单向流入的外部来源同步引擎（通用 ICS 订阅 / 自定义 HTTP 拉取 / 本机 HTTP 推送）。

---

## 核心特性

- **单一领域模型**：只有 `Todo` 实体，分为 `任务（task）` 与 `会议（meeting）` 两种行为类型；会议在结束时间过后一次性自动完成（支持手动撤销且不重复勾回）。
- **四象限 & 列表 & 日历分栏**：
  - 左栏在**四象限**（`重要` / `紧急` 双布尔手动维护）与**时间分组列表**（`已过期 / 今天 / 明天 / 未来 7 天 / 更晚 / 无排期`）间切换；
  - 右栏常驻**月 / 周日历**，仅显示有排期的待办，支持左→右跨栏拖拽排期与日历内拖拽改期。
- **零轮询原生桌面嵌入**：
  - 默认贴在桌面图标层之上、普通窗口之下，隐藏 Dock / 任务栏 / 切换列表，点击即可正常中文输入；
  - 支持托盘菜单与全局快捷键（默认 `Cmd/Ctrl + Shift + D`）一键切换「嵌入桌面 / 浮起置顶」，支持透明度调节、位置锁定与开机自启。
- **定时提醒（不补发）**：仅对定时排期生效，发送系统原生通知；按类型配置默认提前量（会议默认提前 10 分钟，任务默认不提醒）。
- **外部来源单向流入**：
  - 内置通用 **ICS 订阅**（直接兼容 Outlook / Google / iCloud 发布的 `.ics` 链接，自动展开 `DAILY` / `WEEKLY` / `MONTHLY` 重复会议）；
  - 内置 **自定义 HTTP 拉取**（支持自定义 Header 与 `ETag` / `304`）；
  - 内置可选 **本机 HTTP 推送服务**（默认关闭，仅监听 `127.0.0.1` + Bearer Token）；
  - 字段归属权清晰：后续同步仅更新上游标题/排期/类型，**绝不覆盖**你在本地整理的四象限、备注、提醒和完成状态。

---

## 本地开发与构建

### 环境要求
- Node.js >= 20 & `pnpm`
- Rust 工具链（macOS 可通过 `brew install rust` 或 `rustup` 安装）

### 常用命令

```bash
# 安装前端依赖
pnpm install

# 启动 Tauri 桌面端开发模式
pnpm tauri dev

# 仅启动前端浏览器预览（内置内存示例数据）
pnpm dev

# 前端类型检查与生产构建
pnpm build

# 运行 Rust 核心单测与集成测试
cd src-tauri && cargo test

# 打包发布当前平台安装包
pnpm tauri build
```

---

## 外部接口调用示例

在应用顶栏点击 **「来源」** 打开设置面板，可配置以下三种接入方式。

### 1. Outlook / Google / iCloud（ICS 订阅）

1. 在 Outlook 网页端（设置 → 日历 → 共享日历 → 发布日历）复制只读 `.ics` 链接；
2. 在「来源」面板点击 **新增来源**，选择 **通用 ICS 订阅**，粘贴 URL 并设置轮询周期（默认 15 分钟）；
3. 系统会自动展开滚动窗口（默认过去 7 天至未来 30 天）内的重复会议并转为「会议」待办。

### 2. 自定义 HTTP 拉取（`http_pull`）

你的接口返回如下标准 JSON（支持 `ETag` / `304 Not Modified`）：

```json
{
  "items": [
    {
      "external_id": "evt-20261215-review",
      "title": "项目里程碑评审",
      "notes": "同步 Q4 交付物",
      "kind": "meeting",
      "schedule": {
        "kind": "timed",
        "start_at": "2026-12-15T14:00:00+08:00",
        "end_at": "2026-12-15T15:00:00+08:00"
      },
      "important": true,
      "urgent": false
    },
    {
      "external_id": "jira-1042",
      "title": "提交年度预算报告",
      "kind": "task",
      "schedule": {
        "kind": "all_day",
        "start_date": "2026-12-18",
        "end_date": "2026-12-18"
      }
    },
    {
      "external_id": "gh-88",
      "title": "整理技术债清单",
      "kind": "task",
      "schedule": { "kind": "none" }
    }
  ]
}
```

### 3. 本机 HTTP 推送（`local_push`）

在「来源」面板中：
1. 新建一个类型为 **本机 HTTP 推送目标** 的来源，记下它的 `source_id`（如 `src_019...`）；
2. 开启 **本机 HTTP 推送服务（127.0.0.1）**，复制面板中显示的 `Token`。

```bash
export DC_URL="http://127.0.0.1:17890/api/v1"
export DC_TOKEN="<面板复制的 Token>"
export DC_SOURCE="<来源 ID>"

# 健康检查（免鉴权）
curl "$DC_URL/health"

# 增量推送 1..N 条待办（不删除该来源的其他项，适合脚本 / Webhook / AI Agent）
curl -X POST "$DC_URL/sources/$DC_SOURCE/items" \
  -H "Authorization: Bearer $DC_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "items": [
      {
        "external_id": "script-001",
        "title": "检查夜间构建日志",
        "kind": "task",
        "schedule": { "kind": "all_day", "start_date": "2026-12-15", "end_date": "2026-12-15" },
        "important": true,
        "urgent": true
      }
    ]
  }'

# 全量快照对齐（增改列表内项，自动清理不在列表中的未完成项）
curl -X PUT "$DC_URL/sources/$DC_SOURCE/snapshot" \
  -H "Authorization: Bearer $DC_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"items": []}'

# 单条取消/删除（未完成则删除，已完成则保留为本地历史）
curl -X DELETE "$DC_URL/sources/$DC_SOURCE/items/script-001" \
  -H "Authorization: Bearer $DC_TOKEN"
```

### 4. MCP 接入（Claude Code / Cursor / Codex / Kettu 等）

在应用「设置 → 本地 API / MCP」开启本机服务后，会同时暴露符合 **MCP Streamable HTTP (`2025-03-26`)** 规范的 JSON-RPC 2.0 端点：

- **Endpoint**: `http://127.0.0.1:17890/mcp`
- **鉴权**: `Authorization: Bearer <your-token>`（在设置页一键复制）
- **实时联动**: AI 通过 MCP 创建、修改、完成或删除待办后，桌面日历与四象限会实时刷新。

#### 客户端配置示例

```json
{
  "mcpServers": {
    "desktop-calendar": {
      "url": "http://127.0.0.1:17890/mcp",
      "headers": {
        "Authorization": "Bearer <your-token>"
      }
    }
  }
}
```

#### Claude Code 一键添加

```bash
claude mcp add --transport http desktop-calendar http://127.0.0.1:17890/mcp \
  --header "Authorization: Bearer <your-token>"
```

#### 内置 Tools（8 个）

| Tool | 说明 |
| --- | --- |
| `list_todos` | 按完成状态、四象限（Q1–Q4）、类型（task/meeting）、日期范围或关键词查询待办 |
| `get_today_agenda` | 获取今日日程、逾期未完成项以及 Q1 重要且紧急清单 |
| `create_todo` | 新建任务或会议（支持 `none` / `all_day` / `timed`、RFC 3339 时间、链接与提醒） |
| `update_todo` | 按 `id` 局部更新标题、备注、链接、象限、排期或提醒 |
| `complete_todo` | 勾选完成或恢复未完成 |
| `delete_todo` | 删除指定待办 |
| `list_sources` | 查看已配置的外部来源（ICS / HTTP Pull / Local Push）及同步状态 |
| `push_external_items` | 向 `local_push` 来源增量推送或全量快照同步（遵循字段归属保护） |

#### 内置 Resources（3 个）

- `calendar://todos/today` — 今日日程 + 逾期 + Q1 概览（JSON）
- `calendar://todos/active` — 全部未完成待办（JSON）
- `calendar://todos/quadrants` — 按 Q1–Q4 分组的未完成待办（JSON）

---

## 设计文档

- 领域术语表：[CONTEXT.md](CONTEXT.md)
- 第一版功能范围：[docs/scope-v1.md](docs/scope-v1.md)
- 数据模型与 SQLite Schema：[docs/data-model.md](docs/data-model.md)
- 接口契约（Trait / HTTP / Tauri IPC）：[docs/api-contracts.md](docs/api-contracts.md)
- 架构决策记录（ADR）：
  - [ADR-0001：单一待办实体](docs/adr/0001-single-todo-entity.md)
  - [ADR-0002：排期三种形态与时间存储](docs/adr/0002-schedule-shapes-and-time-storage.md)
  - [ADR-0003：零轮询原生桌面嵌入窗口](docs/adr/0003-desktop-embedded-window.md)
  - [ADR-0004：外部来源单向流入架构](docs/adr/0004-external-source-ingestion-architecture.md)
  - [ADR-0005：技术栈与 Rust 核心边界](docs/adr/0005-tech-stack-and-rust-core-boundary.md)
