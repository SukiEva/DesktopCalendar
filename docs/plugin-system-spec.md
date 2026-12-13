# DesktopCalendar — 单向数据源插件系统详细设计与接口契约

> 对应架构决策：[ADR-0006](adr/0006-plugin-system-architecture.md) · 领域术语：[Glossary](glossary.md)

---

## 1. 插件包目录结构与 `manifest.json` 规范

### 1.1 存储路径与包结构
插件统一存放在 `<data_dir>/plugins/<plugin-id>/`（便携模式自动落盘于 `<exe_dir>/data/plugins/<plugin-id>/`）：

```text
<data_dir>/plugins/
└── corp-meeting-sync/
    ├── manifest.json     # 必需：清单、权限与配置表单定义
    ├── index.js          # 必需：ESM 入口脚本（路径由 manifest.entry 指定）
    └── utils.js          # 可选：同目录或子目录的辅助 ESM 模块
```

- **导入支持**：本地目录（复制到 `<data_dir>/plugins/<id>/`）或 `.zip` 压缩包（支持顶层直接是 `manifest.json` 或包裹单层目录）。
- **路径安全**：解压与模块加载均禁止任何 `..` 路径穿越或符号链接逃逸出插件根目录。

### 1.2 `manifest.json` Schema

```json
{
  "apiVersion": 1,
  "id": "corp-meeting-sync",
  "name": "公司内网会议",
  "nameEn": "Corp Intranet Meetings",
  "version": "1.0.0",
  "description": "从公司内网会议系统拉取日程并同步为会议待办",
  "descriptionEn": "Fetch meetings from internal company portal",
  "author": "Internal Tools",
  "entry": "index.js",
  "permissions": {
    "network": [
      "https://meeting.corp.internal/*"
    ]
  },
  "defaults": {
    "pollIntervalMinutes": 15,
    "windowPastDays": 7,
    "windowFutureDays": 30,
    "showInTodos": true
  },
  "configSchema": [
    {
      "key": "baseUrl",
      "type": "string",
      "label": "内网服务地址",
      "labelEn": "Portal Base URL",
      "placeholder": "https://meeting.corp.internal",
      "required": true
    },
    {
      "key": "cookie",
      "type": "secret",
      "label": "登录凭据 (Cookie / Token)",
      "labelEn": "Auth Credential (Cookie / Token)",
      "placeholder": "SESSION=...",
      "required": true
    },
    {
      "key": "includeOptional",
      "type": "boolean",
      "label": "包含可选参会",
      "labelEn": "Include Optional Meetings",
      "default": true
    },
    {
      "key": "roomFilter",
      "type": "select",
      "label": "范围",
      "labelEn": "Scope",
      "default": "mine",
      "options": [
        { "value": "mine", "label": "仅我参与的", "labelEn": "Only Mine" },
        { "value": "team", "label": "整个团队", "labelEn": "Whole Team" }
      ]
    }
  ]
}
```

### 1.3 清单校验规则
- `apiVersion`：必须为 `1`（整型，不匹配则拒绝加载并提示版本不兼容）。
- `id`：正则 `^[a-z0-9][a-z0-9_-]{1,63}$`（全局唯一，作为目录名）。
- `entry`：相对路径，指向插件目录内存在的 `.js` / `.mjs` 文件。
- `permissions.network`：非空字符串数组，每项为以下格式之一：
  - `"*"`（允许任意 `http://` 或 `https://` 地址，导入时前端高亮提醒）；
  - `"https://host/*"`、`"https://*.corp.com/*"`、`"http://10.0.0.1:8080/api/*"`（精确协议 + 域名/通配子域 + 可选端口 + 路径前缀）。
- `configSchema`：字段 `key` 唯一；`type` 仅允许 `string | secret | number | boolean | select | textarea`；`select` 必须提供非空 `options`。

---

## 2. 插件脚本契约与 SDK 类型（`plugin-sdk.d.ts`）

### 2.1 TypeScript 类型声明

```ts
export interface PluginContext {
  /** 当前数据源实例的配置（secret 字段仅在运行时内存中明文注入） */
  readonly config: Record<string, string | number | boolean>;

  /** 宿主计算好的同步时间窗口（Unix 秒） */
  readonly window: {
    readonly now: number;
    readonly pastDays: number;
    readonly futureDays: number;
    readonly startAt: number;
    readonly endAt: number;
  };

  /** 当前应用界面语言 */
  readonly locale: 'zh-CN' | 'en-US';

  /** 受控 HTTP 客户端（受 permissions.network、系统代理与超时约束） */
  readonly http: {
    fetch(url: string, options?: HttpRequestOptions): Promise<HttpResponse>;
  };

  /** 实例级轻量持久化 KV（上限 64 KB；仅在 sync 成功时原子提交） */
  readonly state: {
    get<T = unknown>(key: string): T | null;
    set(key: string, value: unknown): void;
    delete(key: string): void;
  };

  /** 结构化日志（宿主自动脱敏 secret 字段） */
  readonly log: {
    debug(message: string, data?: unknown): void;
    info(message: string, data?: unknown): void;
    warn(message: string, data?: unknown): void;
    error(message: string, data?: unknown): void;
  };
}

export interface HttpRequestOptions {
  method?: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD';
  headers?: Record<string, string>;
  query?: Record<string, string | number | boolean>;
  body?: string;
  json?: unknown;
  form?: Record<string, string>;
  timeoutMs?: number; // 最大不超过宿主硬上限 15000ms
}

export interface HttpResponse {
  status: number;
  ok: boolean;
  headers: Record<string, string>;
  text(): string;
  json<T = unknown>(): T;
}

export type ExternalSchedule =
  | { kind: 'none' }
  | { kind: 'all_day'; start_date: string; end_date: string }
  | { kind: 'timed'; start_at: string | number; end_at?: string | number | null };

export interface ExternalTodoWire {
  external_id: string;
  title: string;
  notes?: string;
  link?: string;
  kind?: 'task' | 'meeting';
  schedule: ExternalSchedule;
  important?: boolean | null;
  urgent?: boolean | null;
}

export interface SyncResult {
  /** 默认 'full'（全量快照）；'upsert' 为增量只增改不删 */
  mode?: 'full' | 'upsert';
  /** 为 true 时等效 HTTP 304，跳过本次入库 */
  notModified?: boolean;
  items: ExternalTodoWire[];
}

export interface TestConnectionResult {
  ok: boolean;
  message?: string;
}

/** 必选导出：拉取并转换外部事项 */
export function sync(ctx: PluginContext): Promise<SyncResult> | SyncResult;

/** 可选导出：快速校验配置与鉴权；未导出时宿主自动回退为 Dry-run 试跑 sync(ctx) */
export function testConnection?(
  ctx: PluginContext,
): Promise<TestConnectionResult> | TestConnectionResult;
```

### 2.2 最小示例插件（公司内网会议）

```js
// <data_dir>/plugins/corp-meeting-sync/index.js
export async function testConnection(ctx) {
  const base = String(ctx.config.baseUrl || '').replace(/\/+$/, '');
  const res = await ctx.http.fetch(`${base}/api/me`, {
    headers: { Cookie: String(ctx.config.cookie || '') },
  });
  if (!res.ok) {
    return { ok: false, message: `鉴权失败 (HTTP ${res.status})` };
  }
  const user = res.json();
  return { ok: true, message: `已连接：${user.name || 'OK'}` };
}

export async function sync(ctx) {
  const base = String(ctx.config.baseUrl || '').replace(/\/+$/, '');
  const etag = ctx.state.get('etag');

  const headers = { Cookie: String(ctx.config.cookie || '') };
  if (etag) headers['If-None-Match'] = etag;

  ctx.log.info('Fetching intranet meetings', {
    startAt: ctx.window.startAt,
    endAt: ctx.window.endAt,
  });

  const res = await ctx.http.fetch(`${base}/api/meetings`, {
    headers,
    query: {
      from: ctx.window.startAt,
      to: ctx.window.endAt,
      scope: String(ctx.config.roomFilter || 'mine'),
    },
  });

  if (res.status === 304) {
    return { notModified: true, items: [] };
  }
  if (!res.ok) {
    throw new Error(`拉取会议失败 (HTTP ${res.status})`);
  }

  if (res.headers['etag']) {
    ctx.state.set('etag', res.headers['etag']);
  }

  const raw = res.json();
  const items = (raw.meetings || [])
    .filter((m) => ctx.config.includeOptional || !m.optional)
    .map((m) => ({
      external_id: String(m.id),
      title: m.subject,
      notes: m.room ? `会议室：${m.room}` : '',
      link: m.joinUrl || '',
      kind: 'meeting',
      schedule: {
        kind: 'timed',
        start_at: m.startTime,
        end_at: m.endTime,
      },
    }));

  return { mode: 'full', items };
}
```

---

## 3. 数据模型与 SQLite Migration v3

### 3.1 Migration v3（`src-tauri/src/db/mod.rs`）
1. **重建 `sources` 表**：将 `source_type` 的 `CHECK` 约束更新为：
   ```sql
   CHECK (source_type IN ('ics', 'http_pull', 'local_push', 'outlook_local', 'plugin'))
   ```
2. **新增 `plugin_source_state` 表**（按数据源实例隔离存储 `ctx.state`，随 `sources` 级联删除）：
   ```sql
   CREATE TABLE IF NOT EXISTS plugin_source_state (
     source_id  TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
     state_json TEXT NOT NULL DEFAULT '{}',
     updated_at INTEGER NOT NULL
   );
   ```
3. **新增 `plugin_sync_logs` 表**（仅保留每个数据源实例最近一次同步/试跑的脱敏日志，避免库膨胀）：
   ```sql
   CREATE TABLE IF NOT EXISTS plugin_sync_logs (
     source_id  TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
     logs_json  TEXT NOT NULL DEFAULT '[]',
     updated_at INTEGER NOT NULL
   );
   ```

### 3.2 `sources.config_json` 结构（`source_type = 'plugin'`）

```json
{
  "plugin_id": "corp-meeting-sync",
  "plugin_config": {
    "baseUrl": "https://meeting.corp.internal",
    "cookie": "SESSION=abc...",
    "includeOptional": true,
    "roomFilter": "mine"
  },
  "poll_interval_minutes": 15,
  "window_past_days": 7,
  "window_future_days": 30,
  "allow_insecure_tls": false,
  "default_important": false,
  "default_urgent": false,
  "show_in_todos": true
}
```

### 3.3 敏感字段（`secret`）脱敏协议
- **读取（`list_sources`）**：后端根据插件 `manifest.configSchema` 识别所有 `type == "secret"` 字段；若值非空，向前端返回固定哨兵 `"__SECRET_SET__"`（前端渲染为占位掩码，绝不下发明文）。
- **更新（`update_source`）**：若前端提交的 `secret` 字段为空字符串或 `"__SECRET_SET__"`，后端保留数据库中已有旧值；若用户输入新值，则覆盖保存；若显式传入 `null`（点击清除），则置空。
- **运行期脱敏器（`Redactor`）**：收集当前实例所有非空 `secret` 原始值（以及 URL 编码形式），对所有 `ctx.log` 消息与 `SourceError` 文本执行全文替换为 `"[REDACTED]"` 后再落盘或返回前端。

---

## 4. Rust 后端架构设计（`src-tauri/src/plugins/`）

### 4.1 依赖变更（`src-tauri/Cargo.toml`）
- `rquickjs = { version = "0.9", features = ["futures", "loader", "macro"] }`：内嵌 QuickJS 异步运行时。
- `zip = { version = "2", default-features = false, features = ["deflate"] }`：纯 Rust `.zip` 插件包解压。
- `reqwest`：将 TLS feature 切换/增加 `rustls-tls-native-roots`（自动信任操作系统根 CA，适配企业内网证书），同时支持按实例构造 `danger_accept_invalid_certs(true)` 客户端（仅当 `allow_insecure_tls == true`）。

### 4.2 模块划分
```text
src-tauri/src/plugins/
├── mod.rs           # 统一导出与公共类型 (PluginInfo, PluginManifest, PluginLogEntry, DryRunReport)
├── manifest.rs      # manifest.json 解析、apiVersion/id/network/configSchema 校验
├── registry.rs      # 扫描 <data_dir>/plugins/、内存缓存、reload()
├── installer.rs     # 导入 .zip / 目录（Zip Slip 防护）、覆盖升级、卸载
├── http_bridge.rs   # 域名白名单匹配、reqwest 代理、15s 超时与 10MB 响应体上限
├── redactor.rs      # secret 掩码与日志/错误全文脱敏
├── runtime.rs       # QuickJS 沙箱实例、32MB 内存限额、30s 总超时、受限目录模块加载器、ctx 注入
└── provider.rs      # 实现 TodoSource / PluginSyncRunner，对接 SyncEngine 与 Dry-run
```

### 4.3 与现有 `SyncEngine` 及后台轮询集成
- `SourceType` 新增 `Plugin` 变体（`#[serde(rename = "plugin")]`）。
- `SyncEngine::sync_pull_source` 分发 `SourceType::Plugin`：
  1. 解析 `PluginSourceConfig`（取 `plugin_id`）。
  2. 从 `PluginRegistry` 查找插件：若不存在，更新 `last_sync_status = 'error'`、`last_sync_error = "PLUGIN_MISSING:<plugin_id>"` 并返回（后台轮询遇到缺失插件时跳过重复报错或静默跳过，直到插件恢复）。
  3. 载入 `plugin_source_state` 中的旧 `state_json`，构造 `Redactor`，在隔离 QuickJS 上下文中执行 `sync(ctx)`。
  4. 将返回结果转换为 `FetchOutcome`（`FullSnapshot` / `UpsertOnly` / `None`），校验全部 `ExternalTodo` 后通过 `apply_payload` 原子写入 `todos` 与更新后的 `plugin_source_state`。
  5. 无论成功或失败，均将脱敏后的 `ctx.log` 写入 `plugin_sync_logs`。

---

## 5. Tauri IPC 契约（Commands & Events）

### 5.1 新增 Commands

| Command | 入参 | 返回值 | 说明 |
| --- | --- | --- | --- |
| `list_plugins` | 无 | `PluginSummary[]` | 列出已安装插件（含元数据、权限、`configSchema`、关联实例数、加载错误） |
| `reload_plugins` | 无 | `PluginSummary[]` | 重新扫描 `<data_dir>/plugins/` 并返回最新列表 |
| `inspect_plugin_package` | `{ path: string }` | `PluginInspectResult` | 导入前预览清单、权限白名单及是否覆盖升级，供用户确认 |
| `install_plugin_package` | `{ path: string }` | `PluginSummary` | 执行 `.zip` 或本地目录导入/覆盖升级 |
| `uninstall_plugin` | `{ plugin_id: string, delete_sources: boolean }` | `void` | 删除插件目录；按用户选择保留（标为缺失）或删除关联数据源 |
| `open_plugins_dir` | 无 | `void` | 用系统文件管理器打开 `<data_dir>/plugins/` |
| `test_plugin_source` | `{ plugin_id: string, source_id?: string, plugin_config: Record<string, unknown>, window_past_days?: number, window_future_days?: number, allow_insecure_tls?: boolean }` | `PluginTestResult` | Dry-run 试跑（编辑态可传 `source_id` 以复用未改动的 `secret`），返回 `{ ok, message, mode, total_items, preview_items, logs }` |
| `get_plugin_source_logs` | `{ source_id: string }` | `PluginLogEntry[]` | 获取某数据源实例最近一次同步的脱敏日志 |

### 5.2 新增/复用 Events
- `plugins:changed`：插件安装、卸载或刷新后触发，前端同步刷新插件与数据源列表。
- 复用现有 `todos:changed`、`sources:sync_status`。

### 5.3 浏览器预览模式（`src/api/tauri.ts`）
- 在 `src/api/tauri.ts` 中为以上 Commands 提供内存 Mock（内置 1 个模拟插件“示例会议插件”），保证 `pnpm dev` 浏览器预览与 UI 调试零报错。

---

## 6. 前端 UI 与交互设计（`SourcesModal.vue`）

严格遵循 `docs/design-system.md`（固定 `680×500px`、全主题 Token、`ToggleSwitch.vue`、`InfoTooltip.vue`、中英双语 100% 对齐、零技术黑话）：

1. **左侧导航**：新增「插件 / Plugins」一级 Tab（共 7 个 Tab：`通用 / 外观 / 提醒 / 日历 / 插件 / AI 与接口 / 关于`）。
2. **「插件」Tab 布局**：
   - **顶部操作栏**：`导入插件（.zip / 文件夹）`、`打开插件目录`、`刷新`。
   - **导入确认卡**：展示插件名称、版本、作者、请求访问的网址范围（若为 `*` 则温和提示“可访问任意网址”）、以及是否为覆盖升级，用户点确认后落盘。
   - **已安装插件列表**：卡片展示名称、版本、简介、关联数据源数量，提供 `创建数据源` 和 `卸载` 按钮（卸载时若有关联数据源，二次确认可选“仅卸载插件”或“同时移除关联数据源”）。
3. **动态表单组件 `src/components/PluginConfigForm.vue`**：
   - 根据 `manifest.configSchema` 自动渲染输入框、密码掩码框（`secret` 支持“已保存，留空保持不变”）、数字框、`ToggleSwitch`（`boolean`）、下拉框（`select`）、多行文本框（`textarea`）。
   - 底部提供 `高级选项` 折叠区（同步时间范围 `pastDays`/`futureDays`、`允许跳过自签证书` 开关）与 `测试连接 / 预览` 按钮。
4. **试跑预览与日志面板**：
   - 点击「测试」后，内联展示测试结果（成功/失败）、拉取到的条数与前 5 条事项预览（标题 + 会议/任务标签 + 时间），以及可展开的运行日志。
5. **与「日历」Tab 联动**：
   - 「日历」Tab 的「添加自定义源」下拉列表中动态包含已安装的插件；
   - 数据源列表中对 `source_type === 'plugin'` 展示对应插件名、支持查看最近日志，并在插件缺失时展示醒目的“插件已移除，同步已暂停”状态标签。

---

## 7. 分阶段实施计划（Conventional Commits）

| 阶段 | 目标与交付物 | 验证方式 |
| --- | --- | --- |
| **Phase 1：数据层与清单注册中心** | SQLite Migration v3、`SourceType::Plugin`、`plugins/manifest.rs`、`plugins/registry.rs`、`plugins/installer.rs`（含 `.zip`/目录导入与路径穿越防护） | `cargo test`（清单校验、Zip Slip 单测、Migration v3 单测） |
| **Phase 2：QuickJS 沙箱与网络桥接** | `plugins/runtime.rs`、`plugins/http_bridge.rs`、`plugins/redactor.rs`（域名白名单、系统 CA / `allow_insecure_tls`、32MB/30s/15s 限制、`ctx.state` 事务提交、日志脱敏） | `cargo test`（本地 mock HTTP 服务端到端跑通 JS 插件、超时/内存/域名拒绝/脱敏单测） |
| **Phase 3：接入 `SyncEngine` 与 Tauri IPC** | `plugins/provider.rs` 接入 `SyncEngine` 与 60s 轮询、缺失插件保护、全部 Tauri Commands、`src/api/tauri.ts` 类型与浏览器预览 Mock | `cargo test` + `pnpm build` |
| **Phase 4：设置界面与调试体验** | `SourcesModal.vue` 新增「插件」Tab、`PluginConfigForm.vue`、导入确认/卸载确认/试跑预览/日志查看、`zh-CN` & `en-US` 双语补全 | `pnpm build` + 浏览器预览与 `pnpm tauri dev` 实测 |
| **Phase 5：SDK 文档与示例插件** | `docs/plugin-development.md`、`docs/plugin-sdk.d.ts`、`examples/plugins/mock-intranet-meetings/` 示例插件、更新 `docs/api-contracts.md` | 实际导入示例插件并在桌面端完成 Dry-run 与自动同步验证 |
