# 领域术语表（Glossary）

本文档维护 DesktopCalendar（桌面日历）的核心领域术语，确保代码、文档、界面文案与架构决策使用一致的命名。

## 核心实体

| 术语（中文） | 术语（英文 / 代码标识） | 定义 |
| --- | --- | --- |
| 待办事项 | `Todo` | 应用内唯一的事项实体，分为 `task`（任务）与 `meeting`（会议）两种类型。 |
| 排期 | `Schedule` | 事项的时间形态：`none`（无日期）、`all_day`（全天，起止日期）、`timed`（定时，起止时间戳；`meeting` 必填 `end_at`）。 |
| 数据源 | `Source` | 外部事项的同步实例，记录 `source_type`、实例配置（`config_json`）、启停状态（`enabled`）、轮询间隔及最近同步状态。 |
| 外部事项 | `ExternalTodo` | 外部来源同步进入 `SyncEngine` 前的标准归一化数据契约，按 `(source_id, external_id)` 做幂等映射。 |
| 单向流入 | Unidirectional Sync | 外部源只向本地生成/更新标题、排期、类型与链接，永不覆盖本地重要/紧急、备注、提醒与完成状态，且本地修改不回写外部系统。 |
| 全量快照 | `FullSnapshot` | 同步引擎模式之一：本次拉取包含目标窗口内全部有效事项；上次存在而本次缺失的未完成事项会被删除，已完成事项保留历史并解除外部绑定。 |
| 增量写入 | `UpsertOnly` | 同步引擎模式之一：只新增或更新本次返回的事项，不因缺失而删除已有事项。 |
| 便携模式 | Portable Mode | 可执行文件同级存在 `portable.flag` 时启用，所有持久化数据（数据库、插件等）存放在 `<exe_dir>/data/` 下。 |

## 插件系统（设计中）

| 术语（中文） | 术语（英文 / 代码标识） | 定义 |
| --- | --- | --- |
| 插件 | `Plugin` | 存放在 `<data_dir>/plugins/<plugin-id>/` 的本地扩展包，由清单文件（`manifest.json`）与 JS 脚本组成，定义一类数据源的拉取与转换逻辑。 |
| 插件包 | Plugin Package | 用于本地导入分发的 `.zip` 压缩包或本地目录，解压后落盘为 `<data_dir>/plugins/<plugin-id>/`。 |
| 插件清单 | `Manifest` (`manifest.json`) | 描述插件元数据（ID、名称、版本、兼容 API 版本）、入口脚本、权限声明及实例配置表单的 JSON 文件。 |
| 插件数据源实例 | Plugin Source (`source_type = 'plugin'`) | 用户基于某个已安装插件创建的具体 `Source` 记录，持有该实例的配置参数与独立同步状态；一个插件可对应 0..N 个实例。 |
| 宿主运行时 | Plugin Host / Runtime | Rust 后端内嵌的轻量 JS 引擎（如 QuickJS）及其受控能力层，负责加载并执行插件脚本。 |
| 宿主能力上下文 | `ctx` (Plugin Context) | 每次调用插件时由宿主注入的沙箱上下文对象，提供 `config`、`http.fetch`、`state`、`log` 等受控能力。 |
| 配置模式 | `configSchema` | `manifest.json` 中声明实例配置字段类型、默认值与双语标签的 Schema，由前端自动渲染配置表单。 |
| 实例状态存储 | Plugin Instance State (`ctx.state`) | 按单个插件数据源实例隔离的轻量 KV 持久化存储（上限 64 KB），用于保存 `etag`、`syncToken`、分页游标或短期令牌。 |
| 敏感字段脱敏 | Secret Redaction | 对 `configSchema` 中标记为 `secret` 的凭据执行的安全边界：仅在 Rust 执行插件时注入，前端仅见掩码、日志与错误中自动抹除。 |
| 同步时间窗口 | Sync Window (`ctx.window`) | 宿主在调用 `sync(ctx)` 时传入的目标拉取时间范围（`now`、`startAt`、`endAt`、`pastDays`、`futureDays`），便于会议类插件按日期查询。 |
| 试跑预览 | Dry-run Preview | 在不写入正式待办表的前提下执行一次 `testConnection` 或 `sync(ctx)`，返回连接状态、归一化待办预览与脱敏日志，用于配置校验与脚本调试。 |
| 插件缺失状态 | Missing Plugin State | 当某插件数据源实例引用的 `plugin_id` 在本地插件目录中不存在时进入的保护状态：暂停自动轮询、在界面标红提示，且不删除已同步待办，待插件恢复后自动续跑。 |
