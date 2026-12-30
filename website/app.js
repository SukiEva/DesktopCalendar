// DesktopCalendar Official Website — Interactive Logic & i18n

const REPO_OWNER = 'SukiEva';
const REPO_NAME = 'DesktopCalendar';
const RELEASES_FALLBACK_URL = `https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/latest`;
const RELEASE_API_URL = `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases/latest`;
const REPO_API_URL = `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}`;
const DEFAULT_VERSION = 'v0.1.13';

const STORAGE_THEME = 'dc_web_theme';
const STORAGE_LANG = 'dc_web_lang';
const SESSION_RELEASE_CACHE = 'dc_web_release_cache_v1';

// ==================== 15 Real Code Agent Themes (from src/themes/presets.ts) ====================
const THEME_PRESETS = [
  // Light (6)
  {
    id: 'claude-light',
    name: 'Claude 暖白',
    nameEn: 'Claude Warm',
    group: 'light',
    bgRgb: '247, 245, 240',
    bgHex: '#F7F5F0',
    surface: '#FFFFFF',
    border: '#E7E3D9',
    ink: '#24221F',
    inkMuted: '#8C877E',
    accent: '#D97757',
    sage: '#5B8A72',
  },
  {
    id: 'codex-light',
    name: 'Codex 极简白',
    nameEn: 'Codex Light',
    group: 'light',
    bgRgb: '247, 247, 248',
    bgHex: '#F7F7F8',
    surface: '#FFFFFF',
    border: '#E3E3E6',
    ink: '#18181B',
    inkMuted: '#71717A',
    accent: '#10A37F',
    sage: '#2563EB',
  },
  {
    id: 'github-light',
    name: 'GitHub 浅色',
    nameEn: 'GitHub Light',
    group: 'light',
    bgRgb: '246, 248, 250',
    bgHex: '#F6F8FA',
    surface: '#FFFFFF',
    border: '#D8DEE4',
    ink: '#1F2328',
    inkMuted: '#656D76',
    accent: '#0969DA',
    sage: '#1A7F37',
  },
  {
    id: 'cursor-light',
    name: 'Cursor 浅色',
    nameEn: 'Cursor Light',
    group: 'light',
    bgRgb: '245, 246, 250',
    bgHex: '#F5F6FA',
    surface: '#FFFFFF',
    border: '#DFE3EC',
    ink: '#1E222B',
    inkMuted: '#737C8F',
    accent: '#4F46E5',
    sage: '#0D9488',
  },
  {
    id: 'linear-light',
    name: 'Linear 浅色',
    nameEn: 'Linear Light',
    group: 'light',
    bgRgb: '247, 248, 250',
    bgHex: '#F7F8FA',
    surface: '#FFFFFF',
    border: '#E4E6EC',
    ink: '#22242B',
    inkMuted: '#7E8494',
    accent: '#5E6AD2',
    sage: '#26B5CE',
  },
  {
    id: 'gemini-light',
    name: 'Gemini 浅色',
    nameEn: 'Gemini Light',
    group: 'light',
    bgRgb: '240, 244, 249',
    bgHex: '#F0F4F9',
    surface: '#FFFFFF',
    border: '#D8E1EE',
    ink: '#1F1F1F',
    inkMuted: '#6F757D',
    accent: '#1A73E8',
    sage: '#1E8E3E',
  },
  // Dark (9)
  {
    id: 'claude-dark',
    name: 'Claude 暖黑',
    nameEn: 'Claude Dark',
    group: 'dark',
    bgRgb: '30, 29, 26',
    bgHex: '#1E1D1A',
    surface: '#292723',
    border: '#38352F',
    ink: '#ECE9E2',
    inkMuted: '#8F897E',
    accent: '#E08666',
    sage: '#6FA388',
  },
  {
    id: 'codex-dark',
    name: 'Codex 深邃黑',
    nameEn: 'Codex Dark',
    group: 'dark',
    bgRgb: '17, 17, 19',
    bgHex: '#111113',
    surface: '#1B1B1F',
    border: '#2B2B31',
    ink: '#E7E7EC',
    inkMuted: '#7C7C88',
    accent: '#19C37D',
    sage: '#60A5FA',
  },
  {
    id: 'github-dark',
    name: 'GitHub 深色',
    nameEn: 'GitHub Dark',
    group: 'dark',
    bgRgb: '13, 17, 23',
    bgHex: '#0D1117',
    surface: '#161B22',
    border: '#30363D',
    ink: '#E6EDF3',
    inkMuted: '#7D8590',
    accent: '#58A6FF',
    sage: '#3FB950',
  },
  {
    id: 'cursor-dark',
    name: 'Cursor 深色',
    nameEn: 'Cursor Dark',
    group: 'dark',
    bgRgb: '18, 19, 24',
    bgHex: '#121318',
    surface: '#1A1C23',
    border: '#2A2D38',
    ink: '#E4E7F2',
    inkMuted: '#757D94',
    accent: '#818CF8',
    sage: '#2DD4BF',
  },
  {
    id: 'linear-dark',
    name: 'Linear 深色',
    nameEn: 'Linear Dark',
    group: 'dark',
    bgRgb: '15, 16, 20',
    bgHex: '#0F1014',
    surface: '#17181E',
    border: '#272935',
    ink: '#E6E8F0',
    inkMuted: '#72778B',
    accent: '#7E8CE0',
    sage: '#4CC9B0',
  },
  {
    id: 'vercel-dark',
    name: 'Vercel 暗夜',
    nameEn: 'Vercel Dark',
    group: 'dark',
    bgRgb: '10, 10, 10',
    bgHex: '#0A0A0A',
    surface: '#141414',
    border: '#262626',
    ink: '#EDEDED',
    inkMuted: '#737373',
    accent: '#3291FF',
    sage: '#50E3C2',
  },
  {
    id: 'windsurf-dark',
    name: 'Windsurf 深青',
    nameEn: 'Windsurf Teal',
    group: 'dark',
    bgRgb: '12, 22, 25',
    bgHex: '#0C1619',
    surface: '#122126',
    border: '#1F353C',
    ink: '#E2F0F2',
    inkMuted: '#6A8A92',
    accent: '#2EE6B8',
    sage: '#38BDF8',
  },
  {
    id: 'gemini-dark',
    name: 'Gemini 深色',
    nameEn: 'Gemini Dark',
    group: 'dark',
    bgRgb: '19, 19, 20',
    bgHex: '#131314',
    surface: '#1E1F20',
    border: '#303134',
    ink: '#E3E3E3',
    inkMuted: '#7F848C',
    accent: '#8AB4F8',
    sage: '#81C995',
  },
  {
    id: 'raycast-dark',
    name: 'Raycast 暗红',
    nameEn: 'Raycast Dark',
    group: 'dark',
    bgRgb: '20, 20, 23',
    bgHex: '#141417',
    surface: '#1D1D22',
    border: '#2E2E36',
    ink: '#ECECF1',
    inkMuted: '#7C7C8A',
    accent: '#FF6363',
    sage: '#4ADE80',
  },
];

// ==================== Copy Snippets (Plain Text for Clipboard) ====================
const MCP_SNIPPETS = {
  claude: `# Add DesktopCalendar MCP to Claude Code
claude mcp add --transport http desktop-calendar \\
  http://127.0.0.1:17890/mcp \\
  --header "Authorization: Bearer <your-access-key>"`,

  json: `{
  "mcpServers": {
    "desktop-calendar": {
      "url": "http://127.0.0.1:17890/mcp",
      "headers": {
        "Authorization": "Bearer <your-access-key>"
      }
    }
  }
}`,

  http: `curl -X POST http://127.0.0.1:17890/api/v1/sources/<source_id>/items \\
  -H "Authorization: Bearer <your-access-key>" \\
  -H "Content-Type: application/json" \\
  -d '{
    "items": [{
      "external_id": "pr-review-42",
      "title": "Review release workflow PR",
      "kind": "task",
      "important": true,
      "schedule": { "kind": "all_day", "start_date": "2026-12-15", "end_date": "2026-12-15" }
    }]
  }'`,
};

const PLUGIN_SNIPPETS = {
  entry: `// Pull meetings from an internal API inside QuickJS sandbox
export async function sync(ctx) {
  const res = await ctx.http.fetch(\`\${ctx.config.endpoint}/meetings\`, {
    headers: { Authorization: \`Bearer \${ctx.config.token}\` },
  });
  const data = JSON.parse(res.body);

  return {
    mode: "full_snapshot",
    items: data.meetings.map((m) => ({
      external_id: String(m.id),
      title: m.subject,
      kind: "meeting",
      url: m.joinUrl,
      schedule: { kind: "timed", start: m.startAt, end: m.endAt },
    })),
  };
}`,

  manifest: `{
  "schema_version": 1,
  "id": "corp.intranet-meetings",
  "name": "Intranet Meetings",
  "version": "0.1.0",
  "entry": "index.js",
  "permissions": {
    "allowed_hosts": ["oa.company.internal"]
  },
  "config_schema": [
    { "key": "endpoint", "type": "url", "required": true },
    { "key": "token", "type": "secret", "required": true }
  ]
}`,
};

// ==================== Translations (zh-CN & en-US) ====================
const I18N = {
  'zh-CN': {
    pageTitle: 'DesktopCalendar（桌面日历）— 贴在桌面上的四象限待办与日历',
    'brand.name': '桌面日历',
    'nav.features': '特性',
    'nav.plugins': '插件',
    'nav.mcp': 'MCP',
    'nav.download': '下载',
    'nav.docs': '文档',
    'nav.downloadCta': '下载',

    'hero.eyebrow': '开源 · 本地优先 · 插件扩展 · 本机 MCP',
    'hero.titleLine1': '贴在桌面上的四象限与日历',
    'hero.titleLine2': '也是 AI Agent 的本机日程中枢',
    'hero.subtitle':
      '自然打通四象限、时间列表与月/周/日视图，零轮询原生嵌入桌面层。内置 QuickJS 数据源插件系统与本机 MCP 服务，既可对接内网会议与 OA，也能直连 Claude、Cursor 与 Codex。',
    'hero.allPlatforms': '全部平台安装包',
    'hero.meta': '免费开源（MIT）· 数据仅存本机 SQLite · 无需账号登录',

    'stage.tab1': '四象限 + 月视图',
    'stage.tab2': '分组列表 + 日视图',
    'stage.tab3': '15 套主题与设置',
    'stage.lightTag': '浅色',
    'stage.darkTag': '深色',
    'stage.zoom': '查看大图',
    'stage.caption.quadrant': 'Claude 暖白主题 · 四象限跨区拖拽排期与跨天连续日程月视图',
    'stage.caption.list': 'Claude 暖黑主题 · 时间分组待办列表与精准时段日视图',
    'stage.caption.themes': '外观设置面板 · 独立配置 6 套浅色与 9 套深色 Code Agent 主题',

    'features.eyebrow': '核心特性',
    'features.title': '克制的设计，只为桌面上的专注流',
    'features.desc': '去掉冗杂的多层项目树与表单负担，把优先级判断、时间排期与桌面常驻做到极致顺手。',

    'bento.c1.tag': '四象限 × 三视图',
    'bento.c1.title': '左栏理清轻重缓急，右栏排进日历',
    'bento.c1.body':
      '左栏在四象限（单象限专注放大、跨象限拖拽）与时间分组列表间自由切换；右栏常驻月 / 周 / 日三视图，支持跨天连续条、拖拽框选时段新建会议与跨栏拖拽排期，顶部 ⌘/Ctrl + F 秒级筛选。',
    'bento.c1.q1': 'Q1 重要且紧急',
    'bento.c1.q2': 'Q2 重要不紧急',
    'bento.c1.q3': 'Q3 不重要但紧急',
    'bento.c1.q4': 'Q4 灵感沉淀',
    'bento.c1.demo1': '产品评审会 · 15:00',
    'bento.c1.demo2': 'Q4 架构文档 · 14–16',
    'bento.c1.calBar1': 'Q4 架构文档（跨天）',
    'bento.c1.calBar2': '15:00 产品评审会',
    'bento.c1.calViews': '月 · 周 · 日实时联动',

    'bento.c2.tag': '原生系统层',
    'bento.c2.title': '零轮询桌面嵌入，呼之即来',
    'bento.c2.body':
      '默认贴合桌面层并隐藏 Dock 与任务栏图标，点击即可编辑；支持位置锁定、开机自启与自适应毛玻璃透明度，随时用全局快捷键一键浮起置顶。',
    'bento.c2.modeDesktop': '当前状态：嵌入桌面层',
    'bento.c2.modeFloating': '当前状态：浮起置顶窗口',
    'bento.c2.trySwitch': '点击体验切换',

    'bento.c3.tag': '会议与提醒',
    'bento.c3.title': '会议结束自动完成，提醒克制不打扰',
    'bento.c3.body':
      '原生区分「任务」与「会议」：会议到达结束时间后一次性自动勾选（手动取消后绝不重复勾回）；定时排期发送系统原生通知，且应用启动时不补发陈旧历史提醒。',
    'bento.c3.meetingBadge': '会议',
    'bento.c3.autoDone': '✓ 结束自动完成',
    'bento.c3.demoTitle': '架构评审与里程碑同步',
    'bento.c3.remindLabel': '提前提醒',

    'bento.c4.tag': '日历订阅与隐私边界',
    'bento.c4.title': '38 国节假日一键订阅，外部同步绝不覆盖本地标注',
    'bento.c4.body':
      '内置中国法定节假日（含调休）及 37 个地区公共假期，支持 Outlook / Apple / Google ICS 订阅、标准 JSON 拉取与本地 .ics / .json / .hol 导入。每个来源独立控制开关与可见性。',
    'bento.c4.extTitle': '外部来源 · 只读同步',
    'bento.c4.src1': '中国法定节假日（含调休）',
    'bento.c4.src2': '37 地区 iCloud 假期',
    'bento.c4.extFields': '仅更新：标题 · 排期 · 类型 · 链接',
    'bento.c4.localTitle': '本机 SQLite · 始终归你',
    'bento.c4.loc1': '重要 / 紧急',
    'bento.c4.loc2': '个人备注',
    'bento.c4.loc3': '提醒 & 完成态',
    'bento.c4.localFields': '永不被远端拉取覆盖或重置',

    'bento.c5.tag': '15 套 Code Agent 主题',
    'bento.c5.title': '为你熟悉的 AI 编程审美而生',
    'bento.c5.body':
      '独立配置 6 套浅色与 9 套深色预设（Claude、Codex、Cursor、Linear、GitHub、Vercel、Windsurf、Gemini、Raycast），低透明度下自动增强文字对比度，透明贴合任意壁纸依旧清晰锐利。',
    'bento.c5.darkGroup': '深色主题 (9)',
    'bento.c5.lightGroup': '浅色主题 (6)',
    'bento.c5.miniQuad': '四象限',
    'bento.c5.miniCal': '日历',
    'bento.c5.task1': '发布 v0.1 官网',
    'bento.c5.task2': '优化 MCP 响应',
    'bento.c5.calMonth': '12 月',
    'bento.c5.today': '今天',
    'bento.c5.event': '15:00 产品评审会',
    'bento.c5.glassLabel': '玻璃透明度预览',

    'plugins.eyebrow': 'QUICKJS 数据源插件系统',
    'plugins.title': '几行 JavaScript，把内网会议与业务日程拉上桌面',
    'plugins.desc':
      '内置轻量级 QuickJS 沙盒运行时，无需安装 Node 或 Python。支持 .zip 一键导入、声明式配置表单、试运行预览与凭据自动脱敏，轻松对接企业内网会议、OA、Jira 或任意私有 HTTP 接口。',
    'plugins.b1': '内置 QuickJS 沙盒 · 零外部运行依赖',
    'plugins.b2': '域名白名单 + 凭据日志自动脱敏',
    'plugins.b3': '.zip 一键导入 · 声明式配置表单',
    'plugins.b4': '试运行预览 + 同步日志排查',
    'plugins.sdkTitle': '沙盒上下文 SDK',
    'plugins.s.fetch': '受域名白名单约束的原生 Rust HTTP 请求（支持系统根证书）',
    'plugins.s.config': '自动渲染自 config_schema 的用户表单配置与密钥字段',
    'plugins.s.state': '按来源隔离的持久化 KV 状态（游标、ETag、增量同步锚点）',
    'plugins.s.log': '自动脱敏 secret 的结构化同步日志，内置日志面板随时查阅',
    'plugins.s.range': '本次同步时间窗口（start / end）与当前时间戳',
    'plugins.useCasesTitle': '典型接入场景',
    'plugins.useCasesTag': '只读单向',
    'plugins.u.oaKey': '企业内网 / OA',
    'plugins.u.oaDesc': '同步内网会议室预约、审批截止日与排班表',
    'plugins.u.issueKey': '研发工单系统',
    'plugins.u.issueDesc': '拉取 Jira / Linear / GitLab 指派给我的截止任务',
    'plugins.u.customKey': '私有 HTTP / Webhook',
    'plugins.u.customDesc': '将任意自定义 JSON 接口映射为四象限与日历日程',
    'plugins.viewDocs': '查看插件开发指南与 TypeScript SDK 类型定义',

    'mcp.eyebrow': 'AI AGENT 原生集成',
    'mcp.title': '让你的 AI 助手直接读写桌面日程',
    'mcp.desc':
      '内置本机 MCP（Streamable HTTP 2025-03-26）与 HTTP Push 接口。默认关闭，开启后仅绑定 127.0.0.1 并强制 Bearer Token 鉴权，AI 的每次增删改都会实时同步刷新你的桌面。',
    'mcp.copy': '复制',
    'mcp.copied': '已复制',
    'mcp.sec1': '仅监听 127.0.0.1 本机回环',
    'mcp.sec2': '默认关闭 · Bearer Token 鉴权',
    'mcp.sec3': 'AI 写入实时触发桌面界面刷新',
    'mcp.sec4': '兼容 Claude / Cursor / Codex',
    'mcp.toolsTitle': '内置 Tools',
    'mcp.resourcesTitle': '实时 Resources',
    'mcp.t.list_todos': '按完成态、象限、类型、日期或关键词检索',
    'mcp.t.get_today_agenda': '汇总今日日程、逾期项与 Q1 核心焦点',
    'mcp.t.create_todo': '新建任务或会议（支持全天/定时/提前提醒）',
    'mcp.t.update_todo': '按需更新标题、象限、排期、备注或链接',
    'mcp.t.complete_todo': '勾选完成或恢复待办为活跃状态',
    'mcp.t.delete_todo': '移除指定 ID 的待办条目',
    'mcp.t.list_sources': '列出全部外部日历来源与最近同步状态',
    'mcp.t.push_external_items': '按单向合并规则批量写入或全量快照对齐',
    'mcp.r.today': '今日排期、逾期与 Q1 焦点 JSON',
    'mcp.r.active': '当前全部未完成待办实时快照',
    'mcp.r.quadrants': '按 Q1–Q4 四象限分组的活跃视图',
    'mcp.viewContracts': '查看完整接口契约与接入示例',

    'download.eyebrow': '下载安装',
    'download.title': '全平台原生构建，即下即用',
    'download.descPrefix': '最新版本',
    'download.descSuffix': '· 基于 Tauri v2 原生打包，轻量低占用。',
    'download.recommended': '推荐',
    'download.portableTag': '免安装',
    'download.macosDesc': 'Universal 安装包（Apple Silicon & Intel）',
    'download.winExeTitle': 'Windows 安装版',
    'download.winExeDesc': 'NSIS 标准安装程序，内置 PecoFence 围栏插件与托盘静默运行',
    'download.winZipTitle': 'Windows 便携版',
    'download.winZipDesc': '解压即用，内置 portable.flag 与 PecoFence 插件目录，数据随目录保存',
    'download.linuxDesc': '通用 x86_64 AppImage，赋予执行权限即运行',
    'download.viewAllReleases': '查看所有历史版本与更新日志',

    'footer.tagline': '面向 macOS、Windows 与 Linux 的极简桌面四象限待办与日历应用。本地优先，开放集成。',
    'footer.docsHeading': '文档与指南',
    'footer.userGuide': '用户使用指南',
    'footer.featureSpec': '功能特性规格',
    'footer.devDocs': '本地开发文档',
    'footer.pluginDocs': '插件开发指南',
    'footer.apiContracts': 'MCP & HTTP 接口契约',
    'footer.dataModel': '数据模型与 Schema',
    'footer.designSystem': '设计语言规范',
    'footer.glossary': '领域术语表',
    'footer.projectHeading': '开源项目',
    'footer.repo': 'GitHub 仓库',
    'footer.releases': 'Releases 发行版',
    'footer.issues': '问题反馈与建议',
    'footer.license': 'MIT 开源协议',
    'footer.copyright': '© DesktopCalendar · 基于 MIT License 开源',

    'smart.macos': '下载 macOS 版',
    'smart.windows': '下载 Windows 版',
    'smart.linux': '下载 Linux 版',
    'smart.default': '下载 DesktopCalendar',
    'smart.sub.macos': 'Universal .dmg · Apple Silicon & Intel',
    'smart.sub.windows': 'x64-setup.exe · NSIS 安装包',
    'smart.sub.linux': 'amd64.AppImage · x86_64',
    'smart.sub.default': 'macOS · Windows · Linux',
  },

  'en-US': {
    pageTitle: 'DesktopCalendar — Four-Quadrant Todos, Calendar & Local MCP',
    'brand.name': 'DesktopCalendar',
    'nav.features': 'Features',
    'nav.plugins': 'Plugins',
    'nav.mcp': 'MCP',
    'nav.download': 'Download',
    'nav.docs': 'Docs',
    'nav.downloadCta': 'Download',

    'hero.eyebrow': 'Open Source · Local-First · Source Plugins · Local MCP',
    'hero.titleLine1': 'Four-quadrant todos & calendar on your desktop.',
    'hero.titleLine2': 'And a local schedule hub for AI agents.',
    'hero.subtitle':
      'Connects Eisenhower Quadrants, time-grouped lists, and Month/Week/Day views with zero-polling desktop embedding. Built-in QuickJS source plugins & local MCP bridge intranet meetings, OA feeds, and Claude, Cursor, or Codex.',
    'hero.allPlatforms': 'All Platforms',
    'hero.meta': 'Free & MIT Open Source · Local SQLite Storage · No Account Required',

    'stage.tab1': 'Quadrants + Month',
    'stage.tab2': 'Grouped List + Day',
    'stage.tab3': '15 Themes & Settings',
    'stage.lightTag': 'Light',
    'stage.darkTag': 'Dark',
    'stage.zoom': 'Inspect',
    'stage.caption.quadrant': 'Claude Warm · Drag tasks across quadrants and schedule directly onto the month grid',
    'stage.caption.list': 'Claude Dark · Time-grouped task list paired with a focused hourly day timeline',
    'stage.caption.themes': 'Appearance Settings · Independently configure 6 light and 9 dark Code Agent themes',

    'features.eyebrow': 'CORE FEATURES',
    'features.title': 'Restrained design built for uninterrupted flow',
    'features.desc':
      'No bloated workspace hierarchies or endless forms — just effortless prioritization, scheduling, and desktop presence.',

    'bento.c1.tag': 'Quadrants × Calendar',
    'bento.c1.title': 'Prioritize on the left, schedule on the right',
    'bento.c1.body':
      'Switch the left pane between Eisenhower Quadrants (single-quadrant zoom, cross-quadrant drag) and a time-grouped list. The right pane keeps Month, Week, and Day calendars always in view with multi-day bars, drag-select meeting creation, and ⌘/Ctrl + F instant filtering.',
    'bento.c1.q1': 'Q1 Urgent & Important',
    'bento.c1.q2': 'Q2 Important',
    'bento.c1.q3': 'Q3 Urgent',
    'bento.c1.q4': 'Q4 Backlog',
    'bento.c1.demo1': 'Design Review · 15:00',
    'bento.c1.demo2': 'Q4 Architecture · 14–16',
    'bento.c1.calBar1': 'Q4 Architecture (Multi-day)',
    'bento.c1.calBar2': '15:00 Design Review',
    'bento.c1.calViews': 'Month · Week · Day synced',

    'bento.c2.tag': 'Native Desktop Layer',
    'bento.c2.title': 'Zero-polling embedding, always a keystroke away',
    'bento.c2.body':
      'Lives cleanly at desktop level without cluttering your Dock or Taskbar. Click directly to edit, lock window bounds, enable launch-at-login, adjust adaptive glass opacity, or toggle floating mode globally.',
    'bento.c2.modeDesktop': 'Current: Embedded on Desktop',
    'bento.c2.modeFloating': 'Current: Floating Above Windows',
    'bento.c2.trySwitch': 'Toggle preview',

    'bento.c3.tag': 'Meetings & Alerts',
    'bento.c3.title': 'Auto-completing meetings, calm native alerts',
    'bento.c3.body':
      'Distinguishes tasks from meetings: meetings auto-complete once after their end time (and stay unchecked if you manually undo them). Timed items trigger native OS notifications without replaying stale backlog alerts on launch.',
    'bento.c3.meetingBadge': 'Meeting',
    'bento.c3.autoDone': '✓ Auto-complete on end',
    'bento.c3.demoTitle': 'Architecture Review & Milestones',
    'bento.c3.remindLabel': 'Remind before',

    'bento.c4.tag': 'Subscriptions & Ownership',
    'bento.c4.title': '38 holiday calendars & strict unidirectional sync',
    'bento.c4.body':
      'Subscribe in one click to China statutory holidays (including adjusted workdays) and 37 iCloud regions, custom ICS feeds (Outlook / Apple / Google), JSON Pull endpoints, or local .ics / .json / .hol files. Per-source visibility and auto-sync switches included.',
    'bento.c4.extTitle': 'External Feeds · Read-only Sync',
    'bento.c4.src1': 'China Holidays (w/ Workdays)',
    'bento.c4.src2': '37 iCloud Regions',
    'bento.c4.extFields': 'Updates only: title · schedule · kind · link',
    'bento.c4.localTitle': 'Local SQLite · Always Yours',
    'bento.c4.loc1': 'Important / Urgent',
    'bento.c4.loc2': 'Personal Notes',
    'bento.c4.loc3': 'Reminders & Done',
    'bento.c4.localFields': 'Never overwritten by external sync',

    'bento.c5.tag': '15 Code Agent Themes',
    'bento.c5.title': 'Crafted for modern AI coding aesthetics',
    'bento.c5.body':
      'Choose independently from 6 light and 9 dark themes inspired by Claude, Codex, Cursor, Linear, GitHub, Vercel, Windsurf, Gemini, and Raycast. Below 72% opacity, muted inks automatically boost contrast so glass mode stays razor-sharp over any wallpaper.',
    'bento.c5.darkGroup': 'Dark Themes (9)',
    'bento.c5.lightGroup': 'Light Themes (6)',
    'bento.c5.miniQuad': 'Quadrants',
    'bento.c5.miniCal': 'Calendar',
    'bento.c5.task1': 'Ship v0.1 website',
    'bento.c5.task2': 'Tune MCP latency',
    'bento.c5.calMonth': 'Dec',
    'bento.c5.today': 'Today',
    'bento.c5.event': '15:00 Design Review',
    'bento.c5.glassLabel': 'Glass Opacity Preview',

    'plugins.eyebrow': 'QUICKJS SOURCE PLUGIN SYSTEM',
    'plugins.title': 'Pull intranet meetings & custom feeds with plain JavaScript',
    'plugins.desc':
      'Powered by an embedded QuickJS sandbox with zero Node or Python dependencies. Supports one-click .zip install, declarative config forms, dry-run preview, and automatic secret redaction for intranet OA, Jira, or any private HTTP endpoint.',
    'plugins.b1': 'Embedded QuickJS sandbox · Zero external runtime',
    'plugins.b2': 'Host allowlist + automatic secret log redaction',
    'plugins.b3': 'One-click .zip import · Declarative config forms',
    'plugins.b4': 'Dry-run preview + built-in sync log viewer',
    'plugins.sdkTitle': 'Sandbox Context SDK',
    'plugins.s.fetch': 'Host-allowlisted native Rust HTTP client with OS root CAs',
    'plugins.s.config': 'Auto-rendered form fields & masked secrets from config_schema',
    'plugins.s.state': 'Per-source persistent KV store for cursors, ETags & sync anchors',
    'plugins.s.log': 'Structured sync logs with automatic secret redaction in the UI',
    'plugins.s.range': 'Sync time window (start / end) and current timestamp',
    'plugins.useCasesTitle': 'Common Integrations',
    'plugins.useCasesTag': 'Read-only Sync',
    'plugins.u.oaKey': 'Intranet / OA',
    'plugins.u.oaDesc': 'Sync corporate meeting rooms, approval deadlines & shift rosters',
    'plugins.u.issueKey': 'Issue Trackers',
    'plugins.u.issueDesc': 'Pull assigned due tasks from Jira, Linear, or self-hosted GitLab',
    'plugins.u.customKey': 'Private HTTP / API',
    'plugins.u.customDesc': 'Map any internal JSON endpoint directly into quadrants & calendar',
    'plugins.viewDocs': 'Read Plugin Development Guide & TypeScript SDK types',

    'mcp.eyebrow': 'NATIVE AI AGENT INTEGRATION',
    'mcp.title': 'Let your AI agent read & update your desktop schedule',
    'mcp.desc':
      'Built-in local MCP (Streamable HTTP 2025-03-26) and HTTP Push API. Disabled by default; once enabled it binds exclusively to 127.0.0.1 with Bearer Token auth, and every agent mutation refreshes your desktop window live.',
    'mcp.copy': 'Copy',
    'mcp.copied': 'Copied',
    'mcp.sec1': 'Loopback-only 127.0.0.1 binding',
    'mcp.sec2': 'Off by default · Bearer Token auth',
    'mcp.sec3': 'Live desktop UI refresh on mutation',
    'mcp.sec4': 'Works with Claude / Cursor / Codex',
    'mcp.toolsTitle': 'Built-in Tools',
    'mcp.resourcesTitle': 'Live Resources',
    'mcp.t.list_todos': 'Filter by status, quadrant, kind, date range, or query',
    'mcp.t.get_today_agenda': "Today's schedule, overdue items & Q1 focus",
    'mcp.t.create_todo': 'Create tasks or meetings (all-day / timed / reminders)',
    'mcp.t.update_todo': 'Patch title, priority, schedule, notes, or URL',
    'mcp.t.complete_todo': 'Mark a todo complete or revert back to active',
    'mcp.t.delete_todo': 'Permanently delete a todo by ID',
    'mcp.t.list_sources': 'Inspect configured external sources & sync status',
    'mcp.t.push_external_items': 'Upsert or snapshot-sync external items safely',
    'mcp.r.today': "Today's agenda, overdue & Q1 focus JSON",
    'mcp.r.active': 'Live snapshot of all active uncompleted todos',
    'mcp.r.quadrants': 'Active todos grouped by Eisenhower Q1–Q4',
    'mcp.viewContracts': 'View full MCP & HTTP API contracts',

    'download.eyebrow': 'DOWNLOAD',
    'download.title': 'Native builds for every major desktop',
    'download.descPrefix': 'Latest release',
    'download.descSuffix': '· Built natively with Tauri v2 for minimal footprint.',
    'download.recommended': 'Recommended',
    'download.portableTag': 'Portable',
    'download.macosDesc': 'Universal bundle for Apple Silicon & Intel Macs',
    'download.winExeTitle': 'Windows Installer',
    'download.winExeDesc': 'NSIS installer with tray silent mode & built-in PecoFence widget plugin',
    'download.winZipTitle': 'Windows Portable',
    'download.winZipDesc': 'Unzip & run with portable.flag and built-in PecoFence plugin folder',
    'download.linuxDesc': 'Universal x86_64 AppImage — chmod +x and launch',
    'download.viewAllReleases': 'View all releases & changelogs on GitHub',

    'footer.tagline':
      'Minimalist desktop four-quadrant todos & calendar for macOS, Windows, and Linux. Local-first and open to AI agents.',
    'footer.docsHeading': 'Documentation',
    'footer.userGuide': 'User Guide',
    'footer.featureSpec': 'Feature Specification',
    'footer.devDocs': 'Development Guide',
    'footer.pluginDocs': 'Plugin Development Guide',
    'footer.apiContracts': 'MCP & HTTP API Contracts',
    'footer.dataModel': 'Data Model & Schema',
    'footer.designSystem': 'Design System',
    'footer.glossary': 'Domain Glossary',
    'footer.projectHeading': 'Project',
    'footer.repo': 'GitHub Repository',
    'footer.releases': 'Releases',
    'footer.issues': 'Issues & Feedback',
    'footer.license': 'MIT License',
    'footer.copyright': '© DesktopCalendar · Released under the MIT License',

    'smart.macos': 'Download for macOS',
    'smart.windows': 'Download for Windows',
    'smart.linux': 'Download for Linux',
    'smart.default': 'Download DesktopCalendar',
    'smart.sub.macos': 'Universal .dmg · Apple Silicon & Intel',
    'smart.sub.windows': 'x64-setup.exe · NSIS Installer',
    'smart.sub.linux': 'amd64.AppImage · x86_64',
    'smart.sub.default': 'macOS · Windows · Linux',
  },
};

const OS_ICONS = {
  macos: `<svg viewBox="0 0 24 24" fill="currentColor"><path d="M18.71 19.5c-.83 1.24-1.71 2.45-3.05 2.47-1.34.03-1.77-.79-3.29-.79-1.53 0-2 .77-3.27.82-1.31.05-2.3-1.32-3.14-2.53C4.25 17 2.94 12.45 4.7 9.39c.87-1.52 2.43-2.48 4.12-2.51 1.28-.02 2.5.87 3.29.87.78 0 2.26-1.07 3.81-.91.65.03 2.47.26 3.64 1.98-.09.06-2.17 1.28-2.15 3.81.03 3.02 2.65 4.03 2.68 4.04-.03.07-.42 1.44-1.38 2.83M15.97 6.33c.64-.78 1.08-1.86.96-2.94-.93.04-2.06.62-2.72 1.4-.58.68-1.1 1.79-.96 2.84 1.04.08 2.08-.52 2.72-1.3z"/></svg>`,
  windows: `<svg viewBox="0 0 24 24" fill="currentColor"><path d="M3 5.55 10.35 4.5v7.05H3V5.55Zm0 12.9 7.35 1.05v-7H3v5.95Zm8.3 1.18L21 21v-8.45h-9.7v7.08Zm0-15.26v7.18H21V3l-9.7 1.37Z"/></svg>`,
  linux: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>`,
  default: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>`,
};

// ==================== Application State ====================
const state = {
  lang: getInitialLang(),
  theme: getInitialTheme(),
  os: detectOS(),
  activeStage: 'quadrant',
  activePluginTab: 'entry',
  activeCodeTab: 'claude',
  activeStudioThemeId: 'claude-dark',
  studioOpacity: 92,
  simMode: 'desktop',
  release: {
    version: DEFAULT_VERSION,
    publishedAt: null,
    assets: {
      macos: null,
      winExe: null,
      winZip: null,
      linux: null,
    },
  },
};

function getInitialLang() {
  try {
    const saved = localStorage.getItem(STORAGE_LANG);
    if (saved === 'zh-CN' || saved === 'en-US') return saved;
  } catch (_) {}
  return 'zh-CN';
}

function getInitialTheme() {
  try {
    const saved = localStorage.getItem(STORAGE_THEME);
    if (saved === 'dark' || saved === 'light') return saved;
  } catch (_) {}
  return 'dark';
}

function detectOS() {
  const platform = (navigator.userAgentData?.platform || navigator.platform || '').toLowerCase();
  const ua = (navigator.userAgent || '').toLowerCase();
  const combined = `${platform} ${ua}`;

  if (combined.includes('mac') || combined.includes('darwin')) return 'macos';
  if (combined.includes('win')) return 'windows';
  if (combined.includes('linux') && !combined.includes('android')) return 'linux';
  return 'default';
}

function t(key) {
  return I18N[state.lang]?.[key] ?? I18N['zh-CN'][key] ?? key;
}

function formatBytes(bytes) {
  if (!bytes || typeof bytes !== 'number') return '';
  const mb = bytes / (1024 * 1024);
  return `${mb.toFixed(1)} MB`;
}

function formatStars(count) {
  if (typeof count !== 'number' || Number.isNaN(count)) return '';
  if (count >= 1000) return `${(count / 1000).toFixed(1)}k`;
  return String(count);
}

// ==================== Theme & Language ====================
function applyTheme(theme) {
  state.theme = theme;
  document.documentElement.setAttribute('data-theme', theme);
  const meta = document.querySelector('meta[name="theme-color"]');
  if (meta) meta.setAttribute('content', theme === 'dark' ? '#09090B' : '#FAF9F6');
  try {
    localStorage.setItem(STORAGE_THEME, theme);
  } catch (_) {}
}

function applyLanguage(lang) {
  state.lang = lang;
  document.documentElement.lang = lang;
  document.title = t('pageTitle');
  try {
    localStorage.setItem(STORAGE_LANG, lang);
  } catch (_) {}

  document.querySelectorAll('[data-i18n]').forEach((el) => {
    const key = el.getAttribute('data-i18n');
    if (key) el.textContent = t(key);
  });

  document.querySelectorAll('[data-lang-opt]').forEach((el) => {
    el.classList.toggle('is-active', el.getAttribute('data-lang-opt') === lang);
  });

  updateStageCaption();
  updateModeSimUI();
  renderThemeStudioSwatches();
  applyStudioTheme(state.activeStudioThemeId);
  renderDownloadBindings();
}

// ==================== Interactive Preview Stage & Lightbox ====================
function setActiveStage(tabKey) {
  state.activeStage = tabKey;

  document.querySelectorAll('[data-stage-tab]').forEach((btn) => {
    const isActive = btn.getAttribute('data-stage-tab') === tabKey;
    btn.classList.toggle('is-active', isActive);
    btn.setAttribute('aria-selected', String(isActive));
  });

  document.querySelectorAll('[data-stage-panel]').forEach((img) => {
    img.classList.toggle('is-active', img.getAttribute('data-stage-panel') === tabKey);
  });

  updateStageCaption();
}

function updateStageCaption() {
  const el = document.getElementById('stage-caption');
  if (!el) return;
  el.textContent = t(`stage.caption.${state.activeStage}`);
}

function openLightbox() {
  const activeImg = document.querySelector('.stage-img.is-active');
  const lightbox = document.getElementById('lightbox');
  const lbImg = document.getElementById('lightbox-img');
  const lbCaption = document.getElementById('lightbox-caption');
  if (!activeImg || !lightbox || !lbImg) return;

  lbImg.src = activeImg.getAttribute('src') || '';
  lbImg.alt = activeImg.getAttribute('alt') || '';
  if (lbCaption) lbCaption.textContent = t(`stage.caption.${state.activeStage}`);
  lightbox.hidden = false;
  document.body.style.overflow = 'hidden';
}

function closeLightbox() {
  const lightbox = document.getElementById('lightbox');
  const lbImg = document.getElementById('lightbox-img');
  if (!lightbox || lightbox.hidden) return;
  lightbox.hidden = true;
  if (lbImg) lbImg.removeAttribute('src');
  document.body.style.overflow = '';
}

// ==================== Interactive Desktop Mode Simulator ====================
function updateModeSimUI() {
  const btn = document.getElementById('mode-sim-btn');
  const textEl = document.getElementById('mode-sim-text');
  if (!btn || !textEl) return;

  btn.setAttribute('data-mode', state.simMode);
  textEl.textContent =
    state.simMode === 'desktop' ? t('bento.c2.modeDesktop') : t('bento.c2.modeFloating');
}

// ==================== Interactive 15-Theme Studio ====================
function renderThemeStudioSwatches() {
  const darkContainer = document.getElementById('dark-theme-swatches');
  const lightContainer = document.getElementById('light-theme-swatches');
  if (!darkContainer || !lightContainer) return;

  darkContainer.innerHTML = '';
  lightContainer.innerHTML = '';

  THEME_PRESETS.forEach((preset) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = `theme-chip${preset.id === state.activeStudioThemeId ? ' is-active' : ''}`;
    btn.setAttribute('role', 'radio');
    btn.setAttribute('aria-checked', String(preset.id === state.activeStudioThemeId));
    btn.setAttribute('data-studio-theme', preset.id);

    const displayName = state.lang === 'en-US' ? preset.nameEn : preset.name;
    btn.innerHTML = `
      <span class="theme-dots" aria-hidden="true">
        <span class="theme-dot-swatch" style="background:${preset.bgHex}"></span>
        <span class="theme-dot-swatch" style="background:${preset.accent}"></span>
        <span class="theme-dot-swatch" style="background:${preset.sage}"></span>
      </span>
      <span>${displayName}</span>
    `;

    btn.addEventListener('click', () => {
      state.activeStudioThemeId = preset.id;
      applyStudioTheme(preset.id);
      document.querySelectorAll('[data-studio-theme]').forEach((chip) => {
        const active = chip.getAttribute('data-studio-theme') === preset.id;
        chip.classList.toggle('is-active', active);
        chip.setAttribute('aria-checked', String(active));
      });
    });

    (preset.group === 'dark' ? darkContainer : lightContainer).appendChild(btn);
  });
}

function applyStudioTheme(themeId) {
  const preset = THEME_PRESETS.find((p) => p.id === themeId) || THEME_PRESETS[6];
  const win = document.getElementById('mini-app-window');
  const nameEl = document.getElementById('mini-app-theme-name');
  if (!win) return;

  const alpha = state.studioOpacity / 100;
  const surfaceAlpha = Math.min(1, alpha + 0.06);

  win.style.setProperty('--mini-bg', `rgba(${preset.bgRgb}, ${alpha.toFixed(2)})`);
  win.style.setProperty(
    '--mini-surface',
    `color-mix(in srgb, ${preset.surface} ${Math.round(surfaceAlpha * 100)}%, transparent)`
  );
  win.style.setProperty('--mini-border', preset.border);
  win.style.setProperty('--mini-ink', preset.ink);
  win.style.setProperty('--mini-muted', alpha < 0.72 ? preset.ink : preset.inkMuted);
  win.style.setProperty('--mini-accent', preset.accent);
  win.style.setProperty('--mini-sage', preset.sage);
  win.style.setProperty(
    '--mini-shadow',
    alpha < 0.72
      ? preset.group === 'dark'
        ? '0 1px 4px rgba(0, 0, 0, 0.72)'
        : '0 1px 4px rgba(255, 255, 255, 0.78)'
      : 'none'
  );

  if (nameEl) {
    nameEl.textContent = state.lang === 'en-US' ? preset.nameEn : preset.name;
  }
}

// ==================== Plugin & MCP Code Tabs & Copy ====================
async function writeClipboard(text) {
  if (!text) return false;
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (_) {}
  }

  const ta = document.createElement('textarea');
  ta.value = text;
  ta.style.position = 'fixed';
  ta.style.opacity = '0';
  document.body.appendChild(ta);
  ta.select();
  let ok = false;
  try {
    document.execCommand('copy');
    ok = true;
  } catch (_) {}
  document.body.removeChild(ta);
  return ok;
}

function setActivePluginTab(tabKey) {
  state.activePluginTab = tabKey;

  document.querySelectorAll('[data-plugin-tab]').forEach((btn) => {
    const active = btn.getAttribute('data-plugin-tab') === tabKey;
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-selected', String(active));
  });

  document.querySelectorAll('[data-plugin-panel]').forEach((pre) => {
    pre.classList.toggle('is-active', pre.getAttribute('data-plugin-panel') === tabKey);
  });

  resetPluginCopyButton();
}

let pluginCopyTimer = null;

function resetPluginCopyButton() {
  const copyBtn = document.getElementById('plugin-copy-btn');
  const label = document.getElementById('plugin-copy-label');
  if (copyBtn) copyBtn.classList.remove('is-copied');
  if (label) label.textContent = t('mcp.copy');
}

async function copyActivePluginSnippet() {
  const text = PLUGIN_SNIPPETS[state.activePluginTab] || '';
  if (await writeClipboard(text)) {
    const copyBtn = document.getElementById('plugin-copy-btn');
    const label = document.getElementById('plugin-copy-label');
    if (copyBtn) copyBtn.classList.add('is-copied');
    if (label) label.textContent = t('mcp.copied');

    clearTimeout(pluginCopyTimer);
    pluginCopyTimer = setTimeout(resetPluginCopyButton, 2000);
  }
}

function setActiveCodeTab(tabKey) {
  state.activeCodeTab = tabKey;

  document.querySelectorAll('[data-code-tab]').forEach((btn) => {
    const active = btn.getAttribute('data-code-tab') === tabKey;
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-selected', String(active));
  });

  document.querySelectorAll('[data-code-panel]').forEach((pre) => {
    pre.classList.toggle('is-active', pre.getAttribute('data-code-panel') === tabKey);
  });

  resetCopyButton();
}

let copyTimer = null;

function resetCopyButton() {
  const copyBtn = document.getElementById('mcp-copy-btn');
  const label = document.getElementById('mcp-copy-label');
  if (copyBtn) copyBtn.classList.remove('is-copied');
  if (label) label.textContent = t('mcp.copy');
}

async function copyActiveSnippet() {
  const text = MCP_SNIPPETS[state.activeCodeTab] || '';
  if (await writeClipboard(text)) {
    const copyBtn = document.getElementById('mcp-copy-btn');
    const label = document.getElementById('mcp-copy-label');
    if (copyBtn) copyBtn.classList.add('is-copied');
    if (label) label.textContent = t('mcp.copied');

    clearTimeout(copyTimer);
    copyTimer = setTimeout(resetCopyButton, 2000);
  }
}

// ==================== GitHub Releases API & Smart Download ====================
function matchReleaseAssets(assets) {
  if (!Array.isArray(assets)) return { macos: null, winExe: null, winZip: null, linux: null };

  const byName = (predicate) => assets.find((a) => typeof a?.name === 'string' && predicate(a.name.toLowerCase()));

  const macos =
    byName((n) => n.includes('universal') && n.endsWith('.dmg')) ||
    byName((n) => n.endsWith('.dmg')) ||
    null;

  const winExe =
    byName((n) => n.endsWith('x64-setup.exe')) ||
    byName((n) => n.includes('setup') && n.endsWith('.exe')) ||
    byName((n) => n.endsWith('.exe')) ||
    null;

  const winZip =
    byName((n) => n.includes('portable') && n.endsWith('.zip')) ||
    byName((n) => n.includes('x64') && n.endsWith('.zip')) ||
    null;

  const linux =
    byName((n) => n.includes('amd64') && n.endsWith('.appimage')) ||
    byName((n) => n.endsWith('.appimage')) ||
    null;

  return { macos, winExe, winZip, linux };
}

function renderDownloadBindings() {
  const { version, publishedAt, assets } = state.release;

  // Version badges
  ['nav-version', 'hero-version', 'download-version'].forEach((id) => {
    const el = document.getElementById(id);
    if (el) el.textContent = version;
  });

  const dateEl = document.getElementById('download-date');
  if (dateEl) {
    dateEl.textContent = publishedAt ? `(${publishedAt})` : '';
  }

  // Highlight recommended platform card
  document.querySelectorAll('[data-rec-for]').forEach((badge) => {
    const match = badge.getAttribute('data-rec-for') === state.os;
    badge.classList.toggle('hidden', !match);
    const card = badge.closest('.download-card');
    if (card) card.classList.toggle('is-recommended', match);
  });

  // Bind 4 download cards
  const cardMap = [
    { cardId: 'dl-card-macos', sizeId: 'dl-size-macos', asset: assets.macos },
    { cardId: 'dl-card-win-exe', sizeId: 'dl-size-win-exe', asset: assets.winExe },
    { cardId: 'dl-card-win-zip', sizeId: 'dl-size-win-zip', asset: assets.winZip },
    { cardId: 'dl-card-linux', sizeId: 'dl-size-linux', asset: assets.linux },
  ];

  cardMap.forEach(({ cardId, sizeId, asset }) => {
    const card = document.getElementById(cardId);
    const sizeEl = document.getElementById(sizeId);
    if (card) {
      card.href = asset?.browser_download_url || RELEASES_FALLBACK_URL;
    }
    if (sizeEl) {
      sizeEl.textContent = asset?.size ? formatBytes(asset.size) : '';
    }
  });

  // Bind Hero Smart Download CTA
  const heroBtn = document.getElementById('hero-download-btn');
  const heroIcon = document.getElementById('hero-os-icon');
  const heroLabel = document.getElementById('hero-download-label');
  const heroSub = document.getElementById('hero-download-sub');

  const primaryAsset =
    state.os === 'macos'
      ? assets.macos
      : state.os === 'windows'
        ? assets.winExe
        : state.os === 'linux'
          ? assets.linux
          : null;

  if (heroIcon) heroIcon.innerHTML = OS_ICONS[state.os] || OS_ICONS.default;
  if (heroLabel) heroLabel.textContent = t(`smart.${state.os}`);
  if (heroSub) {
    const baseSub = t(`smart.sub.${state.os}`);
    const sizeSuffix = primaryAsset?.size ? ` · ${formatBytes(primaryAsset.size)}` : '';
    heroSub.textContent = `${version} · ${baseSub}${sizeSuffix}`;
  }
  if (heroBtn) {
    heroBtn.href = primaryAsset?.browser_download_url || RELEASES_FALLBACK_URL;
  }
}

async function fetchGitHubMetadata() {
  // Check short-lived session cache first
  try {
    const cachedRaw = sessionStorage.getItem(SESSION_RELEASE_CACHE);
    if (cachedRaw) {
      const cached = JSON.parse(cachedRaw);
      if (cached && Date.now() - cached.ts < 15 * 60 * 1000) {
        if (cached.release) {
          state.release = cached.release;
          renderDownloadBindings();
        }
        if (typeof cached.stars === 'number') {
          updateStarsBadge(cached.stars);
        }
        return;
      }
    }
  } catch (_) {}

  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 5000);

  let stars = null;
  try {
    const [relRes, repoRes] = await Promise.allSettled([
      fetch(RELEASE_API_URL, {
        headers: { Accept: 'application/vnd.github+json' },
        signal: controller.signal,
      }),
      fetch(REPO_API_URL, {
        headers: { Accept: 'application/vnd.github+json' },
        signal: controller.signal,
      }),
    ]);

    if (relRes.status === 'fulfilled' && relRes.value.ok) {
      const data = await relRes.value.json();
      if (data && typeof data.tag_name === 'string') {
        state.release = {
          version: data.tag_name,
          publishedAt: typeof data.published_at === 'string' ? data.published_at.slice(0, 10) : null,
          assets: matchReleaseAssets(data.assets),
        };
        renderDownloadBindings();
      }
    }

    if (repoRes.status === 'fulfilled' && repoRes.value.ok) {
      const repoData = await repoRes.value.json();
      if (typeof repoData?.stargazers_count === 'number') {
        stars = repoData.stargazers_count;
        updateStarsBadge(stars);
      }
    }

    try {
      sessionStorage.setItem(
        SESSION_RELEASE_CACHE,
        JSON.stringify({ ts: Date.now(), release: state.release, stars })
      );
    } catch (_) {}
  } catch (_) {
    // Graceful fallback already wired to RELEASES_FALLBACK_URL
  } finally {
    clearTimeout(timeout);
  }
}

function updateStarsBadge(count) {
  const el = document.getElementById('github-stars');
  if (!el || typeof count !== 'number' || count <= 0) return;
  el.textContent = formatStars(count);
  el.classList.remove('hidden');
}

// ==================== Subtle Pointer Spotlight on Bento Cards ====================
function initCardSpotlight() {
  if (
    window.matchMedia('(pointer: coarse)').matches ||
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  ) {
    return;
  }

  document.querySelectorAll('.bento-card').forEach((card) => {
    card.addEventListener('pointermove', (e) => {
      const rect = card.getBoundingClientRect();
      card.style.setProperty('--mx', `${e.clientX - rect.left}px`);
      card.style.setProperty('--my', `${e.clientY - rect.top}px`);
    });
  });
}

// ==================== Event Wiring ====================
function init() {
  // Initial theme + language + preview bindings
  applyTheme(state.theme);
  applyLanguage(state.lang);
  setActiveStage('quadrant');
  setActivePluginTab('entry');
  setActiveCodeTab('claude');
  initCardSpotlight();

  // Theme toggle
  const themeBtn = document.getElementById('theme-toggle');
  if (themeBtn) {
    themeBtn.addEventListener('click', () => {
      applyTheme(state.theme === 'dark' ? 'light' : 'dark');
    });
  }

  // Language toggle
  const langBtn = document.getElementById('lang-toggle');
  if (langBtn) {
    langBtn.addEventListener('click', () => {
      applyLanguage(state.lang === 'zh-CN' ? 'en-US' : 'zh-CN');
    });
  }

  // Mobile menu
  const menuBtn = document.getElementById('mobile-menu-btn');
  const mobileNav = document.getElementById('mobile-nav');
  if (menuBtn && mobileNav) {
    menuBtn.addEventListener('click', () => {
      const nextOpen = mobileNav.hidden;
      mobileNav.hidden = !nextOpen;
      menuBtn.setAttribute('aria-expanded', String(nextOpen));
    });

    mobileNav.querySelectorAll('a').forEach((link) => {
      link.addEventListener('click', () => {
        mobileNav.hidden = true;
        menuBtn.setAttribute('aria-expanded', 'false');
      });
    });
  }

  // Hero stage tabs
  document.querySelectorAll('[data-stage-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.getAttribute('data-stage-tab');
      if (key) setActiveStage(key);
    });
  });

  // Lightbox
  document.getElementById('stage-zoom-btn')?.addEventListener('click', openLightbox);
  document.querySelectorAll('.stage-img').forEach((img) => {
    img.addEventListener('click', openLightbox);
  });
  document.getElementById('lightbox-close')?.addEventListener('click', closeLightbox);
  document.getElementById('lightbox-backdrop')?.addEventListener('click', closeLightbox);
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closeLightbox();
  });

  // Desktop mode simulator toggle
  document.getElementById('mode-sim-btn')?.addEventListener('click', () => {
    state.simMode = state.simMode === 'desktop' ? 'floating' : 'desktop';
    updateModeSimUI();
  });

  // Theme studio opacity slider
  const opacitySlider = document.getElementById('studio-opacity');
  const opacityVal = document.getElementById('studio-opacity-val');
  if (opacitySlider) {
    opacitySlider.addEventListener('input', () => {
      state.studioOpacity = Number(opacitySlider.value);
      if (opacityVal) opacityVal.textContent = `${state.studioOpacity}%`;
      applyStudioTheme(state.activeStudioThemeId);
    });
  }

  // Plugin code tabs & copy
  document.querySelectorAll('[data-plugin-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.getAttribute('data-plugin-tab');
      if (key) setActivePluginTab(key);
    });
  });
  document.getElementById('plugin-copy-btn')?.addEventListener('click', copyActivePluginSnippet);

  // MCP code tabs & copy
  document.querySelectorAll('[data-code-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.getAttribute('data-code-tab');
      if (key) setActiveCodeTab(key);
    });
  });
  document.getElementById('mcp-copy-btn')?.addEventListener('click', copyActiveSnippet);

  // Fetch latest GitHub Release & Stars asynchronously
  fetchGitHubMetadata();
}

init();
