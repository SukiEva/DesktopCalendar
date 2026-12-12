# DesktopCalendar — 接口契约设计

> 覆盖三层接口：
> 1. Rust 内部外部来源扩展接口（`TodoSource` Trait）
> 2. 外部自定义 HTTP 拉取 & 本机 HTTP 推送 JSON 契约
> 3. Tauri IPC 契约（前端 ↔ Rust Commands & Events）

---

## 1. Rust 内部扩展接口（`TodoSource` Trait）

所有内置拉取型来源（`IcsSource`、`HttpPullSource` 及未来任意新协议）都实现同一个 trait，由核心 `SyncEngine` 统一调度与合并：

```rust
use async_trait::async_trait;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalTodo {
    pub external_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_kind")]
    pub kind: TodoKind, // "task" | "meeting"
    pub schedule: Schedule,
    pub important: Option<bool>,
    pub urgent: Option<bool>,
}

/// 同步结果载荷：支持快照对齐或增量写入
pub enum SyncPayload {
    /// 全量快照：不在列表中的未完成待办会被自动清理
    FullSnapshot(Vec<ExternalTodo>),
    /// 增量写入：仅新增/更新，不删除该来源的其他待办
    UpsertOnly(Vec<ExternalTodo>),
}

pub struct SyncContext {
    pub source_id: SourceId,
    pub now_utc: i64,
    pub http_client: reqwest::Client,
    pub etag: Option<String>,
}

pub struct FetchOutcome {
    pub payload: Option<SyncPayload>, // None 表示 304 Not Modified
    pub next_etag: Option<String>,
}

#[async_trait]
pub trait TodoSource: Send + Sync {
    fn source_type(&self) -> &'static str;
    async fn fetch(&self, ctx: &SyncContext) -> Result<FetchOutcome, SourceError>;
}
```

### 核心合并入口
```rust
pub struct SyncReport {
    pub source_id: SourceId,
    pub created: usize,
    pub updated: usize,
    pub deleted: usize,
    pub synced_at: i64,
}

impl SyncEngine {
    pub fn apply_payload(&self, source_id: &str, payload: SyncPayload) -> Result<SyncReport, AppError>;
}
```

---

## 2. 外部自定义 HTTP 契约（Pull & Local Push 共用）

### 2.1 标准 `ExternalTodo` JSON 格式

日期与时间约定：
- `all_day`：纯日期字符串 `"YYYY-MM-DD"`（闭区间）；
- `timed`：RFC 3339 / ISO 8601 带时区时间戳（如 `"2026-12-15T06:00:00Z"` 或 `"2026-12-15T14:00:00+08:00"`），服务端解析后统一转为 UTC Unix 秒。

```json
{
  "external_id": "evt-20261215-standup",
  "title": "项目周会",
  "notes": "同步本周里程碑与风险",
  "kind": "meeting",
  "schedule": {
    "kind": "timed",
    "start_at": "2026-12-15T14:00:00+08:00",
    "end_at": "2026-12-15T15:00:00+08:00"
  },
  "important": true,
  "urgent": false
}
```

另外两种排期写法示例：
```json
// 全天（跨天或单天）
{
  "external_id": "jira-1042",
  "title": "提交年度预算报告",
  "kind": "task",
  "schedule": {
    "kind": "all_day",
    "start_date": "2026-12-18",
    "end_date": "2026-12-18"
  }
}

// 无排期
{
  "external_id": "gh-issue-88",
  "title": "修复 Windows 24H2 图标闪烁",
  "kind": "task",
  "schedule": { "kind": "none" }
}
```

### 2.2 自定义 HTTP 拉取（`http_pull`）协议

应用按 `poll_interval_minutes` 定时请求用户配置的 URL（支持 `If-None-Match` 省流量）：
- **响应状态码**：
  - `200 OK`：返回 JSON 对象（作为 `FullSnapshot` 对齐）：
    ```json
    {
      "items": [ /* ExternalTodo[] */ ]
    }
    ```
  - `304 Not Modified`：跳过本次合并，视为同步成功。
  - 其他状态码或单条数据校验失败：整次同步回滚，不修改现有待办，并记录 `last_sync_status = 'error'` 与 `last_sync_error`。

### 2.3 本机 HTTP 推送（`local_push`）协议

默认关闭；用户在设置中开启后，仅监听 `http://127.0.0.1:<port>`（默认 `17890`）。除健康检查外，所有请求必须携带 `Authorization: Bearer <token>`。

| 方法与路径 | 语义 | 请求体 | 响应 |
|---|---|---|---|
| `GET /api/v1/health` | 健康检查（免鉴权） | 无 | `200 {"status":"ok","version":"0.1.0"}` |
| `PUT /api/v1/sources/{source_id}/snapshot` | **全量快照对齐**（增改列表内项，清理不在列表中的未完成项） | `{"items": [ExternalTodo, ...]}` | `200 SyncReport` |
| `POST /api/v1/sources/{source_id}/items` | **增量写入**（新增或更新 1..N 条，不删除该来源其他项；适合脚本 / Webhook / AI Agent） | `{"items": [ExternalTodo, ...]}` | `200 SyncReport` |
| `DELETE /api/v1/sources/{source_id}/items/{external_id}` | **单条取消/删除**（未完成则删除，已完成则保留为历史并解绑） | 无 | `200 {"deleted": true \| false}` |

错误响应统一格式：
```json
{
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "meeting must have timed schedule with end_at > start_at"
  }
}
```
错误码：`UNAUTHORIZED (401)`、`SOURCE_NOT_FOUND (404)`、`SOURCE_TYPE_MISMATCH (400)`、`VALIDATION_ERROR (422)`、`INTERNAL_ERROR (500)`。

---

## 3. Tauri IPC 契约（前端 ↔ Rust）

### 3.1 TypeScript 共享类型（与 Rust DTO 1:1 对应）

```ts
export type TodoKind = 'task' | 'meeting';
export type Quadrant = 'Q1' | 'Q2' | 'Q3' | 'Q4';
export type RemindMinutes = 0 | 5 | 10 | 15 | 30 | 60;
export type WindowMode = 'desktop' | 'floating';
export type SourceType = 'ics' | 'http_pull' | 'local_push';

export type Schedule =
  | { kind: 'none' }
  | { kind: 'all_day'; start_date: string; end_date: string }
  | { kind: 'timed'; start_at: number; end_at: number | null };

export interface Todo {
  id: string;
  title: string;
  notes: string;
  kind: TodoKind;
  important: boolean;
  urgent: boolean;
  schedule: Schedule;
  remind_before_minutes: RemindMinutes | null;
  completed_at: number | null;
  source_id: string | null;
  external_id: string | null;
  created_at: number;
  updated_at: number;
}

export interface CreateTodoInput {
  title: string;
  notes?: string;
  kind?: TodoKind;
  important?: boolean;
  urgent?: boolean;
  schedule?: Schedule;
  /** 不传则按 kind 自动套用默认提醒；传 null 明确不提醒 */
  remind_before_minutes?: RemindMinutes | null;
}

export interface UpdateTodoInput {
  id: string;
  title?: string;
  notes?: string;
  kind?: TodoKind;
  important?: boolean;
  urgent?: boolean;
  schedule?: Schedule;
  remind_before_minutes?: RemindMinutes | null;
}
```

### 3.2 Tauri Commands 清单

#### 待办管理
| Command | 参数 | 返回 | 说明 |
|---|---|---|---|
| `list_todos` | `{ include_completed?: boolean }` | `Todo[]` | 读取待办列表（单用户本地数据量小，前端按三个视图直接过滤分组） |
| `create_todo` | `input: CreateTodoInput` | `Todo` | 校验不变量并插入；触发 `todos:changed` |
| `update_todo` | `input: UpdateTodoInput` | `Todo` | 修改字段、跨象限拖拽、日历拖拽改期均走此命令 |
| `toggle_todo_complete` | `{ id: string, completed: boolean }` | `Todo` | 勾选或撤销完成（会议撤销不清除 `auto_completed_for_end_at`） |
| `delete_todo` | `{ id: string }` | `void` | 直接删除，无回收站 |

#### 外部来源管理
| Command | 参数 | 返回 | 说明 |
|---|---|---|---|
| `list_sources` | 无 | `SourceView[]` | 返回来源配置与最近同步状态/错误 |
| `create_source` | `CreateSourceInput` | `SourceView` | 新建 ICS / HTTP Pull / Local Push 来源 |
| `update_source` | `UpdateSourceInput` | `SourceView` | 更新名称、启用开关、配置并重建轮询定时器 |
| `delete_source` | `{ id: string }` | `void` | 删除来源（清理未完成项、保留已完成历史） |
| `trigger_source_sync` | `{ id: string }` | `SyncReport` | 立即手动触发一次同步（仅拉取型来源） |

#### 窗口与设置
| Command | 参数 | 返回 | 说明 |
|---|---|---|---|
| `get_settings` | 无 | `AppSettings` | 读取窗口、提醒、通用与本机推送设置 |
| `update_settings` | `Partial<AppSettings>` | `AppSettings` | 保存设置并即时生效（开机自启、快捷键、推送服务启停） |
| `set_window_mode` | `{ mode: WindowMode }` | `WindowMode` | 切换 `desktop`（嵌入桌面）或 `floating`（浮起置顶） |
| `toggle_window_mode` | 无 | `WindowMode` | 在桌面嵌入与浮起置顶间切换 |
| `set_window_locked` | `{ locked: boolean }` | `void` | 锁定/解锁窗口拖动与缩放 |
| `set_window_opacity` | `{ opacity: number }` | `void` | 实时调整窗口背景透明度（`0.2` – `1.0`） |
| `regenerate_push_token` | 无 | `string` | 重新生成本机 HTTP 推送 Bearer Token |

### 3.3 Tauri Events（Rust → 前端推送）

| Event 名称 | Payload | 触发时机 |
|---|---|---|
| `todos:changed` | `{ reason: "crud" \| "auto_complete" \| "sync" \| "local_push" }` | 任何待办数据变化（含后台会议自动完成、定时同步、本机推送） |
| `sources:sync_status` | `{ source_id: string, status: "syncing" \| "ok" \| "error", error?: string, synced_at?: number }` | 外部来源开始/完成同步 |
| `window:mode_changed` | `{ mode: WindowMode }` | 全局快捷键或托盘菜单切换了窗口模式 |

### 3.4 错误返回约定
所有 Tauri Command 统一返回 `Result<T, ApiError>`：
```rust
#[derive(Debug, Serialize)]
pub struct ApiError {
    pub code: String,    // 如 "VALIDATION_ERROR" | "NOT_FOUND" | "SYNC_FAILED" | "DB_ERROR"
    pub message: String, // 可直接展示或映射的简明错误说明
}
```
