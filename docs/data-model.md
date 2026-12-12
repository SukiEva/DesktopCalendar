# DesktopCalendar — 数据模型与存储设计

> 基于 [CONTEXT.md](../CONTEXT.md) 与 [ADR-0001](adr/0001-single-todo-entity.md) – [ADR-0005](adr/0005-tech-stack-and-rust-core-boundary.md)。
> 存储采用 `rusqlite`（bundled）单文件 SQLite，位于系统标准应用数据目录（macOS：`~/Library/Application Support/DesktopCalendar/data.db`；Windows：`%LOCALAPPDATA%\DesktopCalendar\data.db`），开启 `WAL` 与 `PRAGMA foreign_keys = ON`。

---

## 1. Rust 领域模型（单一业务真理）

```rust
pub type TodoId = String;   // UUID v7
pub type SourceId = String; // UUID v7 或内置/自定义短标识

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoKind {
    Task,
    Meeting,
}

/// 象限不落库，由 (important, urgent) 实时推导
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quadrant {
    Q1, // important && urgent
    Q2, // important && !urgent
    Q3, // !important && urgent
    Q4, // !important && !urgent
}

/// 排期的三种互斥形态（ADR-0002）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Schedule {
    None,
    /// 全天：纯日期 YYYY-MM-DD（含起止两端，不做时区换算）
    AllDay {
        start_date: String,
        end_date: String, // 单天时等于 start_date
    },
    /// 定时：UTC Unix 秒级时间戳；会议必须有 end_at 且 end_at > start_at
    Timed {
        start_at: i64,
        end_at: Option<i64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Todo {
    pub id: TodoId,
    pub title: String,
    pub notes: String,
    pub kind: TodoKind,
    pub important: bool,
    pub urgent: bool,
    pub schedule: Schedule,
    /// 仅 schedule 为 Timed 时允许非 None；0 表示准时，其余允许 5/10/15/30/60
    pub remind_before_minutes: Option<u16>,
    /// 完成时间（UTC 秒）；None 表示未完成
    pub completed_at: Option<i64>,
    /// 外部来源关联；本地手动创建时均为 None
    pub source_id: Option<SourceId>,
    pub external_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}
```

### 领域不变量（Domain Invariants）

1. **标题非空**：`title.trim().is_empty()` 禁止写入。
2. **会议约束**：`kind == Meeting` 时，`schedule` 必须是 `Schedule::Timed { start_at, end_at: Some(end) }` 且 `end > start_at`。
3. **全天日期约束**：`Schedule::AllDay` 时，`start_date`、`end_date` 必须合法 `YYYY-MM-DD` 且 `end_date >= start_date`。
4. **提醒约束**：仅 `Schedule::Timed` 允许 `remind_before_minutes.is_some()`；当排期从 `Timed` 改为 `AllDay` 或 `None` 时，自动清空 `remind_before_minutes`。
5. **外部唯一性**：同一 `source_id` 下 `external_id` 全局唯一。

---

## 2. SQLite Schema（Migration `0001_init.sql`）

```sql
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_migrations (
    version    INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL
);

-- 外部来源配置表
CREATE TABLE IF NOT EXISTS sources (
    id               TEXT PRIMARY KEY,
    name             TEXT NOT NULL,
    source_type      TEXT NOT NULL CHECK (source_type IN ('ics', 'http_pull', 'local_push')),
    enabled          INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    config_json      TEXT NOT NULL,
    last_sync_at     INTEGER,
    last_sync_status TEXT CHECK (last_sync_status IN ('ok', 'error')),
    last_sync_error  TEXT,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
);

-- 核心待办表（唯一实体）
CREATE TABLE IF NOT EXISTS todos (
    id                          TEXT PRIMARY KEY,
    title                       TEXT NOT NULL CHECK (length(trim(title)) > 0),
    notes                       TEXT NOT NULL DEFAULT '',
    kind                        TEXT NOT NULL DEFAULT 'task' CHECK (kind IN ('task', 'meeting')),
    important                   INTEGER NOT NULL DEFAULT 0 CHECK (important IN (0, 1)),
    urgent                      INTEGER NOT NULL DEFAULT 0 CHECK (urgent IN (0, 1)),

    -- 排期（三种互斥形态）
    schedule_kind               TEXT NOT NULL DEFAULT 'none' CHECK (schedule_kind IN ('none', 'all_day', 'timed')),
    start_date                  TEXT,    -- YYYY-MM-DD（仅 all_day）
    end_date                    TEXT,    -- YYYY-MM-DD（仅 all_day）
    start_at                    INTEGER, -- UTC Unix 秒（仅 timed）
    end_at                      INTEGER, -- UTC Unix 秒（仅 timed，可选；meeting 必填）

    -- 提醒（仅 timed 允许）
    remind_before_minutes       INTEGER CHECK (
        remind_before_minutes IS NULL
        OR (schedule_kind = 'timed' AND remind_before_minutes IN (0, 5, 10, 15, 30, 60))
    ),
    -- 记录已触发过提醒对应的 start_at；改期后 start_at 变化会自动允许重新提醒
    reminded_for_start_at       INTEGER,

    -- 完成与会议一次性自动完成
    completed_at                INTEGER,
    -- 记录已执行过一次自动完成对应的 end_at；手动撤销后不清空，避免重复勾上
    auto_completed_for_end_at   INTEGER,

    -- 外部来源幂等关联
    source_id                   TEXT REFERENCES sources(id) ON DELETE SET NULL,
    external_id                 TEXT,

    created_at                  INTEGER NOT NULL,
    updated_at                  INTEGER NOT NULL,

    -- 形态一致性约束
    CHECK (
        (schedule_kind = 'none'    AND start_date IS NULL     AND end_date IS NULL     AND start_at IS NULL     AND end_at IS NULL) OR
        (schedule_kind = 'all_day' AND start_date IS NOT NULL AND end_date IS NOT NULL AND end_date >= start_date AND start_at IS NULL AND end_at IS NULL) OR
        (schedule_kind = 'timed'   AND start_date IS NULL     AND end_date IS NULL     AND start_at IS NOT NULL AND (end_at IS NULL OR end_at > start_at))
    ),
    -- 会议必须是带结束时间的定时排期
    CHECK (
        kind != 'meeting' OR (schedule_kind = 'timed' AND start_at IS NOT NULL AND end_at IS NOT NULL)
    ),
    -- source_id 与 external_id 要么同时为空，要么同时非空
    CHECK (
        (source_id IS NULL AND external_id IS NULL) OR (source_id IS NOT NULL AND external_id IS NOT NULL)
    )
);

-- 幂等唯一索引：防止同一外部来源重复生成待办
CREATE UNIQUE INDEX IF NOT EXISTS idx_todos_source_external
    ON todos (source_id, external_id)
    WHERE source_id IS NOT NULL;

-- 视图与调度常用索引
CREATE INDEX IF NOT EXISTS idx_todos_schedule_timed
    ON todos (start_at, end_at)
    WHERE schedule_kind = 'timed';

CREATE INDEX IF NOT EXISTS idx_todos_schedule_all_day
    ON todos (start_date, end_date)
    WHERE schedule_kind = 'all_day';

CREATE INDEX IF NOT EXISTS idx_todos_pending_meetings
    ON todos (end_at)
    WHERE kind = 'meeting' AND completed_at IS NULL;

-- 应用设置 KV 表
CREATE TABLE IF NOT EXISTS app_settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL
);
```

---

## 3. 关键状态机与调度语义

### 3.1 会议一次性自动完成
后台调度器每 30 秒检查一次（以及应用启动时立即执行一次）：
- **命中条件**：`kind = 'meeting' AND completed_at IS NULL AND end_at <= now AND (auto_completed_for_end_at IS NULL OR auto_completed_for_end_at != end_at)`
- **执行动作**：设置 `completed_at = now`、`auto_completed_for_end_at = end_at`、`updated_at = now`，并广播 `todos:changed`。
- **手动撤销**：用户取消勾选时只把 `completed_at = NULL`，**保留 `auto_completed_for_end_at`**，因此不会再次自动勾上。
- **会议改期**：若本地或外部来源把 `end_at` 改为未来的 `new_end_at`：
  - 若该待办先前是**仅因自动完成**而被勾掉的（`completed_at IS NOT NULL AND auto_completed_for_end_at == old_end_at`），则重置 `completed_at = NULL`；
  - 若是用户提前手动勾掉的（`auto_completed_for_end_at IS NULL`），保持已完成不变。

### 3.2 定时提醒（不补发）
后台调度器每 15 秒检查一次（启动时不补发已错过提醒，只在启动瞬间将 `trigger_at < now - 60s` 的未触发项静默标记为 `reminded_for_start_at = start_at`）：
- 触发时刻 `trigger_at = start_at - remind_before_minutes * 60`。
- **命中条件**：`schedule_kind = 'timed' AND completed_at IS NULL AND remind_before_minutes IS NOT NULL AND trigger_at <= now AND trigger_at >= now - 60 AND (reminded_for_start_at IS NULL OR reminded_for_start_at != start_at)`。
- **执行动作**：发送系统原生通知，写入 `reminded_for_start_at = start_at`。

### 3.3 外部来源合并与上游取消算法（ADR-0004）
给定某 `source_id` 拉取或推送得到的一批 `ExternalTodo`：
1. **对每条 `item` 按 `(source_id, item.external_id)` 查找本地记录**：
   - **不存在（首次导入）**：插入新待办。`important`/`urgent` 优先取 `item` 提供的值，否则取该来源配置的默认值（再缺省为 `false`）；`remind_before_minutes` 取当前应用设置中对应 `kind` 的默认值（会议默认 10 分钟、任务默认不提醒）。
   - **已存在（幂等更新）**：
     - 覆盖上游接管字段：`title`、`kind`、`schedule`（若会议 `end_at` 改为未来且先前仅自动完成，重置 `completed_at = NULL`；若排期不再是 `timed`，清空 `remind_before_minutes`）。
     - **绝不覆盖**本地保留字段：`important`、`urgent`、`completed_at`、`remind_before_minutes`、`notes`。
2. **上游取消清理（仅全量快照同步执行，即 `ics`、`http_pull` 和 `local_push` 的 `PUT snapshot`）**：
   - 找出属于该 `source_id`、但 `external_id` 不在本次快照集合中的本地记录：
     - `completed_at IS NULL` → **直接删除**；
     - `completed_at IS NOT NULL` → **保留为历史**（并清空 `source_id`/`external_id` 使其脱离上游）。
3. **删除整个外部来源时**：同一事务内删除该来源下所有 `completed_at IS NULL` 的待办；`completed_at IS NOT NULL` 的记录通过外键 `ON DELETE SET NULL`（同时置空 `external_id`）保留为本地历史。

### 3.4 ICS 滚动窗口展开规则
订阅 `.ics` 时可能包含带 `RRULE` 的重复会议（如每周例会）。`IcsSource` 每次同步时：
- 按配置的滚动窗口（默认：`过去 7 天` 至 `未来 30 天`）展开所有 `VEVENT`（跳过 `STATUS:CANCELLED`）；
- 非重复事件：`external_id = "{uid}"`；
- 重复事件实例：`external_id = "{uid}#{occurrence_start_utc_iso}"`；
- 带具体时刻的 `VEVENT` 映射为 `TodoKind::Meeting` + `Schedule::Timed`（缺 `DTEND` 时默认 `start + 30min`）；纯 `VALUE=DATE` 全天事件映射为 `TodoKind::Task` + `Schedule::AllDay`（注意 RFC 5545 全天 `DTEND` 是**开区间**，落库为闭区间需减 1 天）。

---

## 4. `sources.config_json` 与 `app_settings` 结构

### `sources.config_json`（按 `source_type` 区分）
```jsonc
// source_type = "ics"
{
  "url": "https://outlook.office365.com/owa/calendar/.../calendar.ics",
  "headers": { "Authorization": "Bearer ..." },
  "poll_interval_minutes": 15,
  "window_past_days": 7,
  "window_future_days": 30,
  "default_important": false,
  "default_urgent": false
}

// source_type = "http_pull"
{
  "url": "https://example.com/my-todos",
  "method": "GET",
  "headers": { "X-API-Key": "..." },
  "poll_interval_minutes": 15,
  "default_important": false,
  "default_urgent": false
}

// source_type = "local_push"
{
  "default_important": false,
  "default_urgent": false
}
```

### `app_settings` 键清单
| Key | 默认 JSON | 说明 |
|---|---|---|
| `window` | `{"mode":"desktop","x":null,"y":null,"width":1040,"height":680,"opacity":0.92,"locked":false,"split_ratio":0.45,"left_collapsed":false,"right_collapsed":false,"left_tab":"quadrant","calendar_view":"month"}` | 主窗口布局、位置与外观状态 |
| `reminders` | `{"default_meeting_minutes":10,"default_task_minutes":null}` | 按待办类型的默认提醒提前量 |
| `general` | `{"autostart":false,"global_shortcut":"CmdOrCtrl+Shift+D"}` | 开机自启与全局切浮起快捷键 |
| `local_push` | `{"enabled":false,"port":17890,"token":"<首次生成32字节hex>"}` | 本机 HTTP 推送服务开关与鉴权 |
