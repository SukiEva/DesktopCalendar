# ADR-0006：单向数据源插件系统架构

- 状态：已接受
- 日期：2026-12-13

## 背景
DesktopCalendar（桌面日历）已有内置 `ics`、`http_pull`、`outlook_local`、`local_push` 四类外部来源接入方式（见 ADR-0004）。但在公司内网会议系统、OA、内部工单平台等真实场景中，外部接口往往需要自定义鉴权头/Cookie、多步请求、分页拉取以及非标准 JSON/HTML 字段映射，现有的固定格式 `http_pull` 难以覆盖。

因此需要一套轻量、安全、跨平台的插件系统，允许用户或开发者快速接入自定义外部数据源并自动同步。

## 决策
1. **能力边界（单向数据源拉取）**：
   - 首版插件系统仅作为 **数据源提供者（Source Provider）**，负责拉取外部数据并转换为标准 `ExternalTodo`（`task` / `meeting`）格式，直接接入现有 `SyncEngine` 与后台轮询调度。
   - 严格继承 ADR-0004 的单向流入不变量：绝不回写外部系统，绝不覆盖本地的 `important`、`urgent`、`notes`、`remind_before_minutes` 和 `completed_at`。
   - 首版不引入双向同步、前端 UI 注入或通用事件钩子；现有 `http_pull` 保持兼容不变。
2. **运行时形态（Rust 内嵌轻量 JS 引擎）**：
   - 采用 Rust 后端内嵌轻量 JS 运行时（如 QuickJS / `rquickjs`）执行插件脚本（`manifest.json` + ESM JS 脚本）。
   - 支持插件目录内的相对路径模块 `import`，禁止路径穿越出插件根目录。
   - 零外部本机环境依赖（macOS `.dmg`、Windows 安装版与便携版、Linux `.AppImage` 均开箱即用），安装包体积增幅可控，宿主可完全掌控网络与能力边界。
3. **领域关系（插件 = 数据源模板，1:N 实例化）**：
   - 插件（`Plugin`）定义一类数据源的能力与配置模板；数据源（`Source`）是插件的运行实例（`sources.source_type = 'plugin'`）。
   - 安装一个插件后，用户可基于该插件创建 0 到多个数据源实例，每个实例独立配置参数、启停状态、轮询间隔与 `show_in_todos`，完全复用 `sources` 表和现有同步状态展示。
4. **分发与存储（本地优先）**：
   - 插件统一存放在 `<data_dir>/plugins/<plugin-id>/`（自动兼容便携模式 `<exe_dir>/data/plugins/`）。
   - 首版支持本地目录导入、`.zip` 压缩包导入以及“打开插件目录并刷新”，暂不建设在线插件商店。
5. **沙箱与宿主能力（Host API）**：
   - QuickJS 沙箱内仅通过 `ctx` 暴露三个受控能力：`ctx.http.fetch`（Rust `reqwest` 代理）、`ctx.state`（按数据源实例隔离的小容量 KV，上限 64 KB）与 `ctx.log`（结构化日志，自动脱敏）。
   - 禁止直接访问本地文件系统、环境变量或执行子进程。
6. **网络权限与公司内网适配**：
   - `manifest.json` 必须声明 `permissions.network` 域名白名单（支持通配符或 `["*"]`），导入时向用户明示，运行时由 Rust 宿主强制校验。
   - Rust HTTP 客户端默认信任操作系统根证书（适配企业内部 CA）并遵循系统代理；每个数据源实例提供显式开关（默认关闭）`allow_insecure_tls` 以兼容自签 HTTPS。
   - 施加硬性资源上限：单次 `fetch` 超时 15s、单次 `sync()` 总超时 30s、单次响应体上限 10 MB、JS 运行时内存上限 32 MB。
7. **声明式配置与凭据存储**：
   - `manifest.json` 通过 `configSchema` 声明实例配置字段（`string` / `secret` / `number` / `boolean` / `select` / `textarea` 及中英文标签、默认值、校验规则），前端自动渲染表单，插件无需编写 UI。
   - `secret` 敏感字段统一存储在本地 SQLite（兼容便携模式、避免系统钥匙串跨平台弹窗），并强制执行脱敏边界：返回前端仅展示掩码（编辑留空保留原值）、绝不输出到日志或错误信息、绝不跨插件共享。
8. **脚本入口契约与同步语义**：
   - 必选 `export async function sync(ctx)`：接收 `config`、`window`（`now`/`startAt`/`endAt`/`pastDays`/`futureDays`）、`http`、`state`、`log`、`locale`；返回 `{ mode?: 'full' | 'upsert', notModified?: boolean, items: ExternalTodoWire[] }`（默认 `mode: 'full'` 对应 `FullSnapshot`）。
   - `ctx.state` 的变更具备事务性：仅在 `sync()` 成功且 `items` 校验通过后随同步结果一并提交。
   - 可选 `export async function testConnection(ctx)`：返回 `{ ok: boolean, message?: string }`；未实现时自动回退为 Dry-run 试跑 `sync(ctx)`。
9. **生命周期与防误删保护**：
   - `manifest.json` 声明 `apiVersion: 1`，启动与导入时强制校验兼容性。
   - 导入同 `plugin_id` 新版本时，校验通过后覆盖插件目录并保留已创建的数据源实例及其配置。
   - 卸载插件或插件目录被外部删除时，绝不静默删除已同步待办；关联 `Source` 实例进入「插件缺失」状态并暂停轮询（卸载时若存在关联实例，弹窗让用户选择仅卸载插件或一并移除关联数据源），重新放回插件后无缝恢复。
10. **设置界面布局与调试闭环**：
    - 在固定 `680×500px` 的设置弹窗（`SourcesModal.vue`）中新增独立的「插件（Plugins）」一级 Tab（共 7 个 Tab），管理导入、目录打开、刷新、权限展示、卸载与快捷创建数据源；同时与「日历（Calendars）」Tab 联动展示插件类数据源。
    - 提供「试跑预览（Dry-run）」能力：不写正式待办表，直接展示连接结果、转换后的待办预览及脱敏 `ctx.log` 日志（并保留最近一次同步日志）。
    - 磁盘修改脚本免重启生效（下次同步/测试即加载最新脚本），点击「刷新」重载 `manifest.json`；随库提供开发文档、`plugin-sdk.d.ts` 及模拟公司内网会议的最小示例插件。

## 后果
- 任何公司内网接口或个人定制系统只需编写少量 JS 代码即可接入桌面日历，自动获得幂等去重、字段保护、会议自动完成与提醒能力。
- 无需用户本机安装 Node.js 或 Python，降低跨平台分发与排障成本，且完整兼容便携模式。
- 新增 `source_type = 'plugin'` 需要一次 SQLite 表迁移（放宽 `sources.source_type` 的 `CHECK` 约束，并新增插件实例状态/日志持久化存储）。
- 内嵌 QuickJS 引擎与 `zip` 解压依赖会轻微增加后端编译时间与最终安装包体积（预计约 1–2 MB）。
