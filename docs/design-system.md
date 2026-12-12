# DesktopCalendar 设计语言规范（Design System）

本文档定义 DesktopCalendar 的统一视觉与交互语言，所有新增页面、弹窗与控件均须遵循本规范，确保跨视图风格一致、克制且无技术术语噪音。

---

## 1. 核心原则

1. **克制与通透**：借鉴 Claude / Linear / Code Agent 风格，大面积留白、低对比细线分隔，避免重边框和视觉杂乱。
2. **所有颜色走 CSS 变量**：严禁在组件中硬编码浅色/深色背景或文字色（语义危险色 `#C5503B` 除外），确保 15 套浅色/深色主题与玻璃透明度自适应生效。
3. **文字可读性优先**：窗口透明仅作用于背景与卡片表面（`--bg-alpha` + `color-mix()`），文字始终保持高对比度；弹窗（Modal）独立于透明壳之外，始终 100% 实底。
4. **用户语言**：界面文案与 `?` 提示均使用面向用户的自然语言，不暴露内部实现细节（仅「AI 与集成」页的接入代码片段保留必要技术参数）。

---

## 2. 语义色彩 Token（`src/themes/presets.ts`）

| 类别 | Token | 用途 |
| --- | --- | --- |
| 表面 | `--surface` / `--surface-soft` / `--surface-subtle` / `--surface-muted` / `--recessed` | 实底弹窗、半透明卡片、次级面板、凹槽容器 |
| 边框 | `--border` / `--border-strong` / `--border-grid` | 常规边框、弹窗/悬停强调边框、日历细线网格 |
| 文字 | `--ink-strong` / `--ink` / `--ink-secondary` / `--ink-muted` / `--ink-faint` | 标题、正文、次要信息、辅助说明、占位符 |
| 品牌强调 | `--accent` / `--accent-hover` / `--accent-ink` / `--accent-soft` / `--accent-border` | 主按钮、开启态开关、会议标识、Q1 象限、今日高亮 |
| 柔和语义 | `--sage*`（任务/成功/Q2）、`--ochre*`（紧急/Q3）、`#C5503B`（删除/逾期/错误） | 区分任务与会议、状态反馈 |

---

## 3. 圆角与间距体系

| 层级 | 圆角 | 典型场景 |
| --- | --- | --- |
| 窗口 / 弹窗 / 大容器 | `rounded-2xl` (16px) | 主窗口、设置弹窗、待办弹窗、四象限面板、日历外框 |
| 卡片 / 按钮 / 输入框 / 凹槽 | `rounded-xl` (12px) | 待办卡片、主/次按钮、输入框、下拉框、分段控件外框、设置分组块 |
| 内嵌滑块 / 小胶囊 / 图标按钮 | `rounded-lg` (8px) | 分段控件激活项、顶部图标按钮、小型标签 |
| 徽章 / 极小芯片 | `rounded-md` (6px) | 象限角标、日历日程条、国家代码标签 |
| 开关 / 圆形勾选 / 今日圆点 | `rounded-full` | 滑块开关（Switch）、任务完成圆圈、今日日期数字 |

---

## 4. 控件规范

### 4.1 开关（Switch）— 统一使用 `ToggleSwitch.vue`
- **所有布尔开/关状态必须使用滑块开关**，禁止混用原生 `<input type="checkbox">` 或文字徽章按钮来表达开关（待办完成勾选圆圈除外）。
- 视觉样式：圆角胶囊轨道 + 白色圆形滑块，开启态 `bg-[var(--accent)]`，关闭态 `bg-[var(--border-strong)]`。
- 两种尺寸：
  - `md`（默认，`h-5 w-9`，滑块 `14px`）：用于设置页独立配置项（开机自动启动、开启本机连接服务）。
  - `sm`（紧凑，`h-4 w-7`，滑块 `12px`）：用于工具栏与列表行内开关（显示已完成、单个日历来源的「启用」与「在待办显示」开关）。

### 4.2 按钮层级（Buttons）
| 类型 | 样式规范 | 用途 |
| --- | --- | --- |
| **主按钮（Primary）** | `rounded-xl bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)] disabled:opacity-60` | 新建待办、保存/创建、检查更新、添加来源、应用 |
| **次按钮（Secondary）** | `rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1.5 text-xs font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]` | 取消、复制、重新生成、今天 |
| **柔和强调按钮（Soft Accent）** | `rounded-xl border border-[var(--accent-border)] bg-[var(--accent-soft)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]` | 浮起置顶激活态、筛选激活态、打开外部链接 |
| **图标按钮（Ghost Icon）** | `rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]` | 刷新、明暗切换、锁定、折叠栏、专注放大、关闭 |
| **危险按钮（Danger）** | `rounded-xl px-2.5 py-1.5 font-medium text-[#C5503B] transition hover:bg-[#C5503B]/10`（图标态为 `rounded-lg p-1.5`） | 删除待办、删除日历来源 |

### 4.3 分段控件（Segmented Control）
- 用于 2~3 项互斥模式切换（如 `四象限 | 列表`、`月 | 周 | 日`、`中文 | English`、`浅色 | 深色 | 跟随系统`、`近期 | 全部`）。
- 外层容器：`rounded-xl bg-[var(--recessed)] p-0.5`（较大区域可用 `p-1`）。
- 激活项：`rounded-lg bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]`。
- 未激活项：`text-[var(--ink-muted)] hover:text-[var(--ink)]`。

### 4.4 输入框与下拉框（Inputs & Selects）
- 统一采用 `rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none transition focus:border-[var(--accent)]`。

### 4.5 弹窗（Modals）与拖拽交互
- 遮罩层：`fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-xs` + `var(--overlay-bg)`。
- **设置弹窗固定尺寸**：`680 × 500px`（`max-w-[94vw] max-h-[88vh]`），切换左侧任何标签页均不得改变窗口尺寸。
- **提示气泡（`InfoTooltip.vue`）**：凡需补充说明的功能统一使用 `?` 悬浮提示，通过 `<Teleport to="body">` + `position: fixed` 渲染并自动避让窗口边缘，禁止使用括号长注释破坏排版。
- **直接拖拽**：待办卡片支持整卡直接按住拖动（`draggable="true"` + `cursor-grab active:cursor-grabbing`），不额外占用空间展示拖拽手柄图标。

---

## 5. 排版与数字

- 应用标题与弹窗主标题使用 `.font-editorial`，其余正文统一无衬线字体。
- 所有时间、日期、计数角标、版本号使用 `tabular-nums` 等宽数字，防止刷新或切换时抖动。
- 多行或长标题卡片必须使用 `min-w-0` + `truncate` 或 `line-clamp-2 break-words`，禁止文本撑破网格。
