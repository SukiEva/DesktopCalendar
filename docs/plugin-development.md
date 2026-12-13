# 插件开发指南（Source Plugin Development）

DesktopCalendar（桌面日历）内置轻量级 QuickJS 沙箱引擎，只需编写一个 `manifest.json` 和一个标准 ES Module 脚本（`index.js`），即可把公司内网会议系统、OA、工单平台或任意自定义接口接入桌面日历，自动获得定时轮询、幂等去重、本地字段保护、会议自动完成与提醒通知能力。

> 完整架构设计与接口契约见 [插件架构与接口契约](plugin-system-spec.md) · 架构决策见 [ADR-0006](adr/0006-plugin-system-architecture.md)

---

## 1. 快速开始

### 1.1 插件目录结构
每个插件是一个独立目录（或打包为 `.zip` 压缩包），落盘在应用数据目录的 `plugins/<plugin-id>/` 下（便携版自动存放在 `<exe_dir>/data/plugins/<plugin-id>/`）：

```text
corp-meeting-sync/
├── manifest.json     # 必需：插件元数据、域名权限与配置表单
├── index.js          # 必需：ESM 入口脚本（路径由 manifest.entry 指定）
└── helper.js         # 可选：同目录或子目录的辅助 ESM 模块（仅允许相对路径 import）
```

### 1.2 安装与调试流程
1. 打开桌面日历 **设置 → 插件**。
2. 点击 **导入插件包** 选择 `.zip` 文件（或点击 **打开目录 📁** 将开发中的插件目录放进去，再点击 **刷新 ↻**）。
3. 在插件卡片上点击 **创建数据源**，填写表单后点 **测试连接 / 预览**，即可在不写入正式待办表的前提下预览转换结果与运行日志。
4. **免重启调试**：修改 `index.js` 保存后，下次点「测试连接 / 预览」或「立即同步」会自动加载最新代码；修改 `manifest.json` 后点一次 **刷新 ↻** 即可生效。

---

## 2. `manifest.json` 清单规范

```json
{
  "apiVersion": 1,
  "id": "corp-meeting-sync",
  "name": "公司内网会议",
  "nameEn": "Corp Intranet Meetings",
  "version": "1.0.0",
  "description": "从公司内网会议系统拉取日程并同步为会议待办",
  "descriptionEn": "Fetch meetings from internal company portal",
  "author": "Your Name",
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
      "labelEn": "Auth Credential",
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
      "key": "scope",
      "type": "select",
      "label": "拉取范围",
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

### 字段说明
- **`apiVersion`**：固定填 `1`。
- **`id`**：全局唯一标识，仅允许 2–64 位小写字母、数字、`-` 和 `_`（正则 `^[a-z0-9][a-z0-9_-]{1,63}$`）。
- **`permissions.network`**：声明允许访问的网址白名单（支持通配子域如 `https://*.corp.com/api/*`，也支持 `["*"]` 适配用户自填任意内网地址）。重定向后的目标地址同样受此白名单校验。
- **`configSchema`**：支持 6 种表单控件类型：
  - `string`（单行文本）、`secret`（密码掩码输入，后端自动脱敏且不写入日志）、`number`（数字）、`boolean`（开关）、`select`（下拉选择，需提供 `options`）、`textarea`（多行文本）。

---

## 3. 脚本契约与 `ctx` API

插件入口文件必须使用标准 ES Module 语法，导出必选的 `sync(ctx)` 以及可选的 `testConnection(ctx)`：

### 3.1 `ctx` 上下文能力

| 属性 / 方法 | 说明 |
| --- | --- |
| `ctx.config` | 当前数据源实例的配置对象（`secret` 字段仅在运行期内存中明文注入） |
| `ctx.window` | 宿主计算的同步时间窗口（Unix 秒）：`{ now, pastDays, futureDays, startAt, endAt }` |
| `ctx.locale` | 当前应用语言：`'zh-CN'` 或 `'en-US'` |
| `ctx.http.fetch(url, options?)` | 受控异步 HTTP 客户端。`options` 支持 `method`、`headers`、`query`、`body`、`json`、`form`、`timeoutMs`（上限 15000ms）。返回 `{ status, ok, headers, text(), json() }` |
| `ctx.state` | 实例级持久化 KV：`get(key)`、`set(key, val)`、`delete(key)`（上限 64 KB；仅在 `sync()` 成功时原子提交，适合保存 `etag` / 游标 / 刷新后的令牌） |
| `ctx.log` | 结构化日志：`debug` / `info` / `warn` / `error(message, data?)`。所有 `secret` 值会自动脱敏为 `[REDACTED]` |

### 3.2 `sync(ctx)` 返回格式

```ts
{
  mode?: 'full' | 'upsert',   // 默认 'full'（全量快照）；'upsert' 仅增改不删
  notModified?: boolean,      // 为 true 时跳过本次入库（等效 HTTP 304）
  items: ExternalTodoWire[]
}
```

每条 `ExternalTodoWire` 支持三种排期形态（`kind: 'meeting'` 必须使用 `timed` 且提供 `end_at`）：

```json
{
  "external_id": "mtg-1001",
  "title": "架构评审会",
  "notes": "3F 会议室 B",
  "link": "https://meeting.corp.internal/join/1001",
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

- `timed` 的 `start_at` / `end_at` 同时支持 **RFC 3339 字符串** 与 **Unix 秒时间戳**。
- `all_day`：`{ "kind": "all_day", "start_date": "2026-12-18", "end_date": "2026-12-18" }`（仅适用于 `kind: "task"`）。
- `none`：`{ "kind": "none" }`（无排期任务）。

> **单向流入保护**：`important` / `urgent` / `notes` 仅在首次导入时生效，后续同步**绝不会**覆盖你在桌面日历里修改的重要/紧急、备注、提醒和完成状态。

---

## 4. 完整示例：对接公司内网会议接口

```js
// index.js
function buildHeaders(config) {
  const cred = String(config.cookie || '').trim();
  return cred ? { Cookie: cred } : {};
}

export async function testConnection(ctx) {
  const base = String(ctx.config.baseUrl || '').replace(/\/+$/, '');
  const res = await ctx.http.fetch(`${base}/api/meetings`, {
    headers: buildHeaders(ctx.config),
    query: { from: ctx.window.startAt, to: ctx.window.endAt },
  });
  if (!res.ok) {
    return { ok: false, message: `鉴权或请求失败 (HTTP ${res.status})` };
  }
  const data = res.json();
  return { ok: true, message: `连接成功，检测到 ${(data.meetings || []).length} 条会议` };
}

export async function sync(ctx) {
  const base = String(ctx.config.baseUrl || '').replace(/\/+$/, '');
  const headers = buildHeaders(ctx.config);
  const etag = ctx.state.get('etag');
  if (etag) headers['If-None-Match'] = String(etag);

  ctx.log.info('Fetching intranet meetings', {
    from: ctx.window.startAt,
    to: ctx.window.endAt,
  });

  const res = await ctx.http.fetch(`${base}/api/meetings`, {
    headers,
    query: {
      from: ctx.window.startAt,
      to: ctx.window.endAt,
      scope: String(ctx.config.scope || 'mine'),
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
      title: String(m.subject).trim(),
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

## 5. 内网适配、打包分发与安全限制

- **企业证书与系统代理**：宿主 HTTP 客户端默认信任操作系统根证书并遵循系统代理。若公司内网使用未导入系统的自签名 HTTPS 证书，可在数据源配置的 **高级选项** 中开启「允许自签 HTTPS 证书」。
- **打包为 `.zip` 分发**：直接将插件目录压缩为 `.zip`（支持顶层直接是 `manifest.json` 或包含单层插件文件夹），同事通过「导入插件包」即可一键安装或覆盖升级。
- **沙箱与资源上限**：
  - 禁止访问本地文件系统、环境变量与系统命令；
  - 单次 HTTP 请求超时 **15 秒**、响应体上限 **10 MB**；
  - 单次 `sync()` 总超时 **30 秒**、JS 内存上限 **32 MB**、`ctx.state` 上限 **64 KB**。
