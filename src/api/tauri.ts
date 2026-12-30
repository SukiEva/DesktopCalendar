import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { computeNextSchedule } from '@/utils/recurrence';
import {
  isPecoFenceRuntime,
  pecofenceInvoke,
  pecofenceOpenExternalUrl,
  pecofenceWriteClipboard,
  subscribePecoFenceChanges,
} from '@/api/pecofence';
import {
  formatLocalDate,
  type AiSettings,
  type AppSettings,
  type ApplySyncRulesReport,
  type CalendarMode,
  type CreateTodoInput,
  type FontFamilyId,
  type Locale,
  type PlatformCapabilities,
  type PluginInspectResult,
  type PluginListResponse,
  type PluginLogEntry,
  type PluginSummary,
  type PluginTestRunOutput,
  type Schedule,
  type SourceType,
  type SourceView,
  type SystemFont,
  type ThemeMode,
  type Todo,
  type UpdateTodoInput,
  type WindowMode,
} from '@/types/domain';

export interface CreateSourceInput {
  name: string;
  source_type: SourceType;
  enabled?: boolean;
  config_json: Record<string, unknown>;
}

export interface UpdateSourceInput {
  id: string;
  name?: string;
  enabled?: boolean;
  config_json?: Record<string, unknown>;
}

export interface SyncReport {
  source_id: string;
  created: number;
  updated: number;
  deleted: number;
  synced_at: number;
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  release_url: string;
  release_notes: string;
  published_at: string | null;
}

export const APP_VERSION = '0.1.13';
export const GITHUB_REPO_URL = 'https://github.com/SukiEva/DesktopCalendar';
export const GITHUB_RELEASES_URL = 'https://github.com/SukiEva/DesktopCalendar/releases';
export const GITHUB_ISSUES_URL = 'https://github.com/SukiEva/DesktopCalendar/issues';
export const PLUGIN_DOCS_URL =
  'https://calendar.sukiu.top/docs/#plugin-development';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export { isPecoFenceRuntime };

// Browser-only in-memory fallback for `pnpm dev` UI preview without Rust runtime
let previewTodos: Todo[] = createSeedPreviewTodos();
let previewSources: SourceView[] = [
  {
    id: 'src_preview_outlook',
    name: 'Outlook 日历（示例 ICS）',
    source_type: 'ics',
    enabled: true,
    config_json: {
      url: 'https://outlook.office365.com/owa/calendar/example/calendar.ics',
      poll_interval_minutes: 15,
      window_past_days: 7,
      window_future_days: 90,
      default_important: false,
      default_urgent: false,
    },
    last_sync_at: Math.floor(Date.now() / 1000) - 300,
    last_sync_status: 'ok',
    last_sync_error: null,
  },
];
let previewSettings: AppSettings = {
  window: {
    mode: 'desktop',
    x: null,
    y: null,
    width: 1040,
    height: 680,
    opacity: 0.92,
    locked: false,
    split_ratio: 0.46,
    left_collapsed: false,
    right_collapsed: false,
    left_tab: 'quadrant',
    calendar_view: 'month',
    theme_mode: 'light',
    light_theme: 'claude-light',
    dark_theme: 'claude-dark',
    locale: 'zh-CN',
    font_family: 'system',
    font_size: 16,
  },
  reminders: {
    default_meeting_minutes: 10,
    default_task_minutes: null,
  },
  general: {
    autostart: false,
    global_shortcut: 'CmdOrCtrl+Shift+D',
    start_minimized_to_tray: false,
  },
  local_push: {
    enabled: false,
    port: 17890,
    token: 'preview-token',
  },
  proxy: {
    mode: 'system',
    url: '',
    scopes: {
      updates: true,
      feeds: true,
      plugins: true,
      ai: true,
    },
  },
  sync_rules: [],
  ai: {
    base_url: '',
    api_key: '',
    model: '',
    report_prompt: '',
  },
};

function createSeedPreviewTodos(): Todo[] {
  const now = Math.floor(Date.now() / 1000);
  const today = new Date();
  const todayStr = formatLocalDate(today);
  const tomorrow = new Date(today);
  tomorrow.setDate(today.getDate() + 1);
  const tomorrowStr = formatLocalDate(tomorrow);

  const meetingStart = new Date(today);
  meetingStart.setHours(15, 0, 0, 0);
  const meetingEnd = new Date(today);
  meetingEnd.setHours(16, 0, 0, 0);

  return [
    {
      id: 'preview-1',
      parent_id: null,
      title: '产品评审会',
      notes: '同步桌面嵌入窗口与外部来源契约',
      link: 'https://claude.ai',
      kind: 'meeting',
      important: true,
      urgent: true,
      schedule: {
        kind: 'timed',
        start_at: Math.floor(meetingStart.getTime() / 1000),
        end_at: Math.floor(meetingEnd.getTime() / 1000),
      },
      recurrence: {
        freq: 'weekly',
        interval: 1,
        weekdays: [],
        until_date: null,
      },
      remind_before_minutes: 10,
      completed_at: null,
      source_id: null,
      external_id: null,
      sort_order: 1,
      created_at: now - 3600,
      updated_at: now - 3600,
    },
    {
      id: 'preview-2',
      parent_id: null,
      title: '提交 Q4 架构文档',
      notes: '',
      link: 'https://github.com/SukiEva/DesktopCalendar',
      kind: 'task',
      important: true,
      urgent: false,
      schedule: {
        kind: 'all_day',
        start_date: tomorrowStr,
        end_date: formatLocalDate(new Date(today.getFullYear(), today.getMonth(), today.getDate() + 3)),
      },
      recurrence: null,
      remind_before_minutes: null,
      completed_at: null,
      source_id: null,
      external_id: null,
      sort_order: 2,
      created_at: now - 1800,
      updated_at: now - 1800,
    },
    {
      id: 'preview-2-1',
      parent_id: 'preview-2',
      title: '梳理数据模型与迁移脚本',
      notes: '',
      link: '',
      kind: 'task',
      important: true,
      urgent: false,
      schedule: { kind: 'all_day', start_date: todayStr, end_date: todayStr },
      recurrence: null,
      remind_before_minutes: null,
      completed_at: now - 600,
      source_id: null,
      external_id: null,
      sort_order: 0,
      created_at: now - 1700,
      updated_at: now - 600,
    },
    {
      id: 'preview-2-2',
      parent_id: 'preview-2',
      title: '补充前端多级交互说明',
      notes: '',
      link: '',
      kind: 'task',
      important: true,
      urgent: false,
      schedule: { kind: 'all_day', start_date: tomorrowStr, end_date: tomorrowStr },
      recurrence: null,
      remind_before_minutes: null,
      completed_at: null,
      source_id: null,
      external_id: null,
      sort_order: 0,
      created_at: now - 1600,
      updated_at: now - 1600,
    },
    {
      id: 'preview-2-2-1',
      parent_id: 'preview-2-2',
      title: '确认日历子任务展示样式',
      notes: '',
      link: '',
      kind: 'task',
      important: true,
      urgent: false,
      schedule: { kind: 'none' },
      recurrence: null,
      remind_before_minutes: null,
      completed_at: null,
      source_id: null,
      external_id: null,
      sort_order: 0,
      created_at: now - 1500,
      updated_at: now - 1500,
    },
    {
      id: 'preview-3',
      parent_id: null,
      title: '回复测试环境权限申请',
      notes: '',
      link: '',
      kind: 'task',
      important: false,
      urgent: true,
      schedule: { kind: 'all_day', start_date: todayStr, end_date: todayStr },
      recurrence: null,
      remind_before_minutes: null,
      completed_at: null,
      source_id: null,
      external_id: null,
      sort_order: 3,
      created_at: now - 900,
      updated_at: now - 900,
    },
    {
      id: 'preview-4',
      parent_id: null,
      title: '整理无排期灵感清单',
      notes: '拖拽我到右侧日历可以快速排期',
      link: '',
      kind: 'task',
      important: false,
      urgent: false,
      schedule: { kind: 'none' },
      recurrence: null,
      remind_before_minutes: null,
      completed_at: null,
      source_id: null,
      external_id: null,
      sort_order: 4,
      created_at: now - 300,
      updated_at: now - 300,
    },
  ];
}

export async function listTodos(includeCompleted = true): Promise<Todo[]> {
  if (isTauriRuntime()) {
    return invoke<Todo[]>('list_todos', { includeCompleted });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<Todo[]>('list_todos', { includeCompleted });
  }
  return previewTodos.filter((t) => includeCompleted || t.completed_at === null);
}

export async function createTodo(input: CreateTodoInput): Promise<Todo> {
  if (isTauriRuntime()) {
    return invoke<Todo>('create_todo', { input });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<Todo>('create_todo', { input });
  }
  const now = Math.floor(Date.now() / 1000);
  const kind = input.kind ?? 'task';
  const schedule = input.schedule ?? { kind: 'none' };
  const rawLinks =
    input.links !== undefined
      ? input.links
          .map((l) => ({
            label: l.label?.trim() ?? '',
            url: l.url?.trim() ?? '',
            is_primary: Boolean(l.is_primary),
          }))
          .filter((l) => l.url.length > 0)
      : input.link?.trim()
        ? [{ label: '', url: input.link.trim(), is_primary: true }]
        : [];
  const primaryIdx = Math.max(0, rawLinks.findIndex((l) => l.is_primary));
  const normalizedLinks = rawLinks.map((l, i) => ({ ...l, is_primary: i === primaryIdx }));
  const todo: Todo = {
    id: `preview-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    parent_id: input.parent_id ?? null,
    title: input.title.trim(),
    notes: input.notes ?? '',
    link: normalizedLinks[primaryIdx]?.url ?? '',
    links: normalizedLinks,
    kind,
    important: input.important ?? false,
    urgent: input.urgent ?? false,
    schedule,
    recurrence: schedule.kind !== 'none' ? (input.recurrence ?? null) : null,
    remind_before_minutes:
      schedule.kind === 'timed'
        ? (input.remind_before_minutes ?? (kind === 'meeting' ? 10 : null))
        : null,
    completed_at: null,
    source_id: null,
    external_id: null,
    sort_order: 0,
    created_at: now,
    updated_at: now,
  };
  previewTodos = [todo, ...previewTodos];
  return todo;
}

export async function updateTodo(input: UpdateTodoInput): Promise<Todo> {
  if (isTauriRuntime()) {
    return invoke<Todo>('update_todo', { input });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<Todo>('update_todo', { input });
  }
  const now = Math.floor(Date.now() / 1000);
  const idx = previewTodos.findIndex((t) => t.id === input.id);
  if (idx === -1) throw new Error('Todo not found');
  const current = previewTodos[idx];
  const nextSchedule = input.schedule ?? current.schedule;
  const rawNextLinks =
    input.links !== undefined
      ? input.links
          .map((l) => ({
            label: l.label?.trim() ?? '',
            url: l.url?.trim() ?? '',
            is_primary: Boolean(l.is_primary),
          }))
          .filter((l) => l.url.length > 0)
      : input.link !== undefined
        ? input.link.trim()
          ? [{ label: '', url: input.link.trim(), is_primary: true }]
          : []
        : current.links ?? (current.link ? [{ label: '', url: current.link, is_primary: true }] : []);
  const nextPrimaryIdx = Math.max(0, rawNextLinks.findIndex((l) => l.is_primary));
  const nextLinks = rawNextLinks.map((l, i) => ({ ...l, is_primary: i === nextPrimaryIdx }));
  const updated: Todo = {
    ...current,
    parent_id: input.parent_id !== undefined ? input.parent_id : current.parent_id,
    title: input.title !== undefined ? input.title.trim() : current.title,
    notes: input.notes !== undefined ? input.notes : current.notes,
    link: nextLinks[nextPrimaryIdx]?.url ?? '',
    links: nextLinks,
    kind: input.kind ?? current.kind,
    important: input.important ?? current.important,
    urgent: input.urgent ?? current.urgent,
    schedule: nextSchedule,
    recurrence:
      nextSchedule.kind === 'none'
        ? null
        : input.recurrence !== undefined
          ? input.recurrence
          : current.recurrence,
    remind_before_minutes:
      nextSchedule.kind === 'timed'
        ? (input.remind_before_minutes !== undefined
            ? input.remind_before_minutes
            : current.remind_before_minutes)
        : null,
    updated_at: now,
  };
  previewTodos = previewTodos.map((t) => (t.id === updated.id ? updated : t));
  return updated;
}

export async function toggleTodoComplete(id: string, completed: boolean): Promise<Todo> {
  if (isTauriRuntime()) {
    return invoke<Todo>('toggle_todo_complete', { id, completed });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<Todo>('toggle_todo_complete', { id, completed });
  }
  const now = Math.floor(Date.now() / 1000);
  const idx = previewTodos.findIndex((t) => t.id === id);
  if (idx === -1) throw new Error('Todo not found');
  const current = previewTodos[idx];
  const updated: Todo = {
    ...current,
    completed_at: completed ? now : null,
    recurrence: completed && current.recurrence ? null : current.recurrence,
    updated_at: now,
  };
  let nextTodos = previewTodos.map((t) => (t.id === id ? updated : t));
  if (completed && current.recurrence) {
    const nextSched = computeNextSchedule(current.schedule, current.recurrence);
    if (nextSched) {
      const nextOccurrence: Todo = {
        ...current,
        id: `preview-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        schedule: nextSched,
        completed_at: null,
        created_at: now,
        updated_at: now,
      };
      nextTodos = [nextOccurrence, ...nextTodos];
    }
  }
  previewTodos = nextTodos;
  return updated;
}

export async function deleteTodo(id: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('delete_todo', { id });
    return;
  }
  if (isPecoFenceRuntime()) {
    await pecofenceInvoke<void>('delete_todo', { id });
    return;
  }
  const toDelete = new Set<string>([id]);
  let added = true;
  while (added) {
    added = false;
    for (const item of previewTodos) {
      if (item.parent_id && toDelete.has(item.parent_id) && !toDelete.has(item.id)) {
        toDelete.add(item.id);
        added = true;
      }
    }
  }
  previewTodos = previewTodos.filter((t) => !toDelete.has(t.id));
}

export async function reorderTodos(orderedIds: string[]): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('reorder_todos', { orderedIds });
    return;
  }
  if (isPecoFenceRuntime()) {
    await pecofenceInvoke<void>('reorder_todos', { orderedIds });
    return;
  }
  const orderMap = new Map(orderedIds.map((id, idx) => [id, idx + 1]));
  previewTodos = previewTodos.map((t) =>
    orderMap.has(t.id) ? { ...t, sort_order: orderMap.get(t.id)! } : t,
  );
}

export async function rescheduleTodos(
  items: Array<{ id: string; schedule: Schedule }>,
): Promise<number> {
  if (items.length === 0) return 0;
  if (isTauriRuntime()) {
    return invoke<number>('reschedule_todos', { items });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<number>('reschedule_todos', { items });
  }
  const now = Math.floor(Date.now() / 1000);
  const byId = new Map(items.map((i) => [i.id, i.schedule]));
  let updated = 0;
  previewTodos = previewTodos.map((t) => {
    const nextSchedule = byId.get(t.id);
    if (!nextSchedule) return t;
    updated += 1;
    return {
      ...t,
      schedule: nextSchedule,
      remind_before_minutes: nextSchedule.kind === 'timed' ? t.remind_before_minutes : null,
      updated_at: now,
    };
  });
  return updated;
}

export async function getSettings(): Promise<AppSettings> {
  if (isTauriRuntime()) {
    return invoke<AppSettings>('get_settings');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<AppSettings>('get_settings');
  }
  return structuredClone(previewSettings);
}

export async function setWindowMode(mode: WindowMode): Promise<WindowMode> {
  if (isTauriRuntime()) {
    return invoke<WindowMode>('set_window_mode', { mode });
  }
  previewSettings.window.mode = mode;
  return mode;
}

export async function hideToTray(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('hide_to_tray');
  }
}

export async function setWindowLocked(locked: boolean): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('set_window_locked', { locked });
    return;
  }
  previewSettings.window.locked = locked;
}

export async function setWindowOpacity(opacity: number): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('set_window_opacity', { opacity });
    return;
  }
  previewSettings.window.opacity = opacity;
}

export interface WindowLayoutPatch {
  split_ratio?: number;
  left_collapsed?: boolean;
  right_collapsed?: boolean;
  left_tab?: 'quadrant' | 'list';
  calendar_view?: CalendarMode;
  theme_mode?: ThemeMode;
  light_theme?: string;
  dark_theme?: string;
  locale?: Locale;
  font_family?: FontFamilyId;
  font_size?: number;
}

export async function saveWindowLayout(patch: WindowLayoutPatch): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('save_window_layout', { patch });
    return;
  }
  if (isPecoFenceRuntime()) {
    await pecofenceInvoke<void>('save_window_layout', { patch });
    return;
  }
  Object.assign(previewSettings.window, patch);
}

export async function updateSettings(settings: AppSettings): Promise<AppSettings> {
  if (isTauriRuntime()) {
    return invoke<AppSettings>('update_settings', { settings });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<AppSettings>('update_settings', { settings });
  }
  previewSettings = structuredClone(settings);
  return structuredClone(previewSettings);
}

export interface RestoreBackupReport {
  sources_restored: number;
  todos_restored: number;
}

export async function exportBackupJson(): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>('export_backup_json');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<string>('export_backup_json');
  }
  return JSON.stringify(
    {
      version: 1,
      exported_at: Math.floor(Date.now() / 1000),
      settings: previewSettings,
      sources: previewSources,
      todos: previewTodos,
    },
    null,
    2,
  );
}

export async function restoreBackupJson(rawJson: string): Promise<RestoreBackupReport> {
  if (isTauriRuntime()) {
    return invoke<RestoreBackupReport>('restore_backup_json', { rawJson });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<RestoreBackupReport>('restore_backup_json', { rawJson });
  }
  const parsed = JSON.parse(rawJson) as {
    settings?: AppSettings;
    sources?: SourceView[];
    todos?: Todo[];
  };
  if (parsed.settings) previewSettings = structuredClone(parsed.settings);
  if (Array.isArray(parsed.sources)) previewSources = structuredClone(parsed.sources);
  if (Array.isArray(parsed.todos)) previewTodos = structuredClone(parsed.todos);
  return {
    sources_restored: previewSources.length,
    todos_restored: previewTodos.length,
  };
}

export async function applySyncRulesToExisting(): Promise<ApplySyncRulesReport> {
  if (isTauriRuntime()) {
    return invoke<ApplySyncRulesReport>('apply_sync_rules_to_existing');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<ApplySyncRulesReport>('apply_sync_rules_to_existing');
  }
  return { matched: 0, updated: 0 };
}

export async function testAiConnection(ai: AiSettings): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>('test_ai_connection', { ai });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<string>('test_ai_connection', { ai });
  }
  return 'OK (preview)';
}

export async function generateAiReport(
  period: 'daily' | 'weekly',
  markdownContext: string,
  locale: Locale,
): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>('generate_ai_report', {
      period,
      markdownContext,
      locale,
    });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<string>('generate_ai_report', {
      period,
      markdownContext,
      locale,
    });
  }
  return `${markdownContext}\n\n> (Preview mode: AI generation runs in desktop app)`;
}

export async function regeneratePushToken(): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>('regenerate_push_token');
  }
  const token = `preview-${Math.random().toString(36).slice(2, 14)}`;
  previewSettings.local_push.token = token;
  return token;
}

export async function listSources(): Promise<SourceView[]> {
  if (isTauriRuntime()) {
    return invoke<SourceView[]>('list_sources');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<SourceView[]>('list_sources');
  }
  return structuredClone(previewSources);
}

export async function createSource(input: CreateSourceInput): Promise<SourceView> {
  if (isTauriRuntime()) {
    return invoke<SourceView>('create_source', { input });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<SourceView>('create_source', { input });
  }
  const src: SourceView = {
    id: `src_${Date.now().toString(36)}`,
    name: input.name.trim(),
    source_type: input.source_type,
    enabled: input.enabled ?? true,
    config_json: input.config_json,
    last_sync_at: null,
    last_sync_status: null,
    last_sync_error: null,
  };
  previewSources = [...previewSources, src];
  return structuredClone(src);
}

export async function updateSource(input: UpdateSourceInput): Promise<SourceView> {
  if (isTauriRuntime()) {
    return invoke<SourceView>('update_source', { input });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<SourceView>('update_source', { input });
  }
  const idx = previewSources.findIndex((s) => s.id === input.id);
  if (idx === -1) throw new Error('Source not found');
  const next: SourceView = {
    ...previewSources[idx],
    name: input.name !== undefined ? input.name.trim() : previewSources[idx].name,
    enabled: input.enabled !== undefined ? input.enabled : previewSources[idx].enabled,
    config_json: input.config_json ?? previewSources[idx].config_json,
  };
  previewSources = previewSources.map((s) => (s.id === next.id ? next : s));
  return structuredClone(next);
}

export async function deleteSource(id: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('delete_source', { id });
    return;
  }
  if (isPecoFenceRuntime()) {
    await pecofenceInvoke<void>('delete_source', { id });
    return;
  }
  previewSources = previewSources.filter((s) => s.id !== id);
}

export async function triggerSourceSync(id: string): Promise<SyncReport> {
  if (isTauriRuntime()) {
    return invoke<SyncReport>('trigger_source_sync', { id });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<SyncReport>('trigger_source_sync', { id });
  }
  const now = Math.floor(Date.now() / 1000);
  previewSources = previewSources.map((s) =>
    s.id === id ? { ...s, last_sync_at: now, last_sync_status: 'ok', last_sync_error: null } : s,
  );
  return { source_id: id, created: 0, updated: 0, deleted: 0, synced_at: now };
}

export async function importLocalFile(input: {
  name: string;
  format: 'ics' | 'hol' | 'json';
  content: string;
  show_in_todos?: boolean;
}): Promise<SyncReport> {
  if (isTauriRuntime()) {
    return invoke<SyncReport>('import_local_file', { input });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<SyncReport>('import_local_file', { input });
  }
  const now = Math.floor(Date.now() / 1000);
  const id = `src_local_${Date.now()}`;
  previewSources = [
    ...previewSources,
    {
      id,
      name: input.name,
      source_type: input.format === 'json' ? 'http_pull' : 'ics',
      enabled: false,
      config_json: {
        local_import: true,
        format: input.format,
        show_in_todos: Boolean(input.show_in_todos),
      },
      last_sync_at: now,
      last_sync_status: 'ok',
      last_sync_error: null,
    },
  ];
  return { source_id: id, created: 0, updated: 0, deleted: 0, synced_at: now };
}

export async function copyTextToClipboard(text: string): Promise<void> {
  if (isPecoFenceRuntime()) {
    await pecofenceWriteClipboard(text);
    return;
  }
  await navigator.clipboard.writeText(text);
}

export async function openExternalUrl(url: string): Promise<void> {
  const trimmed = url.trim();
  if (!trimmed) return;
  if (isTauriRuntime()) {
    await invoke<void>('open_external_url', { url: trimmed });
    return;
  }
  if (isPecoFenceRuntime()) {
    await pecofenceOpenExternalUrl(trimmed);
    return;
  }
  window.open(trimmed, '_blank', 'noopener,noreferrer');
}

function parseSemverTuple(raw: string): [number, number, number] {
  const core = raw.trim().replace(/^v/i, '').split(/[-+]/)[0] ?? '';
  const [a = 0, b = 0, c = 0] = core.split('.').map((n) => Number.parseInt(n, 10) || 0);
  return [a, b, c];
}

function isNewerSemver(current: string, latest: string): boolean {
  const [c1, c2, c3] = parseSemverTuple(current);
  const [l1, l2, l3] = parseSemverTuple(latest);
  if (l1 !== c1) return l1 > c1;
  if (l2 !== c2) return l2 > c2;
  return l3 > c3;
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  if (isTauriRuntime()) {
    return invoke<UpdateCheckResult>('check_for_updates');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<UpdateCheckResult>('check_for_updates');
  }
  const res = await fetch(
    'https://api.github.com/repos/SukiEva/DesktopCalendar/releases/latest',
    { headers: { Accept: 'application/vnd.github+json' } },
  );
  if (res.status === 404) {
    return {
      current_version: APP_VERSION,
      latest_version: APP_VERSION,
      has_update: false,
      release_url: GITHUB_RELEASES_URL,
      release_notes: '',
      published_at: null,
    };
  }
  if (!res.ok) {
    throw new Error(`HTTP ${res.status}`);
  }
  const data = (await res.json()) as {
    tag_name?: string;
    html_url?: string;
    body?: string;
    published_at?: string;
  };
  const latest = (data.tag_name ?? APP_VERSION).trim().replace(/^v/i, '');
  return {
    current_version: APP_VERSION,
    latest_version: latest,
    has_update: isNewerSemver(APP_VERSION, latest),
    release_url: data.html_url ?? GITHUB_RELEASES_URL,
    release_notes: (data.body ?? '').trim(),
    published_at: data.published_at ?? null,
  };
}

export async function getPlatformCapabilities(): Promise<PlatformCapabilities> {
  if (isTauriRuntime()) {
    return invoke<PlatformCapabilities>('get_platform_capabilities');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<PlatformCapabilities>('get_platform_capabilities');
  }
  return { os: 'web', outlook_local_available: false };
}

export async function listSystemFonts(): Promise<SystemFont[]> {
  if (isTauriRuntime()) {
    return invoke<SystemFont[]>('list_system_fonts');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<SystemFont[]>('list_system_fonts');
  }
  return [
    { family: 'PingFang SC', label: '苹方-简' },
    { family: 'Hiragino Sans GB', label: '冬青黑体简体中文' },
    { family: 'Songti SC', label: '宋体-简' },
    { family: 'Kaiti SC', label: '楷体-简' },
    { family: 'SF Pro Text', label: 'SF Pro Text' },
    { family: 'Helvetica Neue', label: 'Helvetica Neue' },
    { family: 'Georgia', label: 'Georgia' },
    { family: 'Menlo', label: 'Menlo' },
    { family: 'Microsoft YaHei', label: '微软雅黑' },
    { family: 'Segoe UI', label: 'Segoe UI' },
  ];
}

export async function onTodosChanged(cb: () => void): Promise<UnlistenFn> {
  if (isTauriRuntime()) {
    return listen('todos:changed', () => cb());
  }
  if (isPecoFenceRuntime()) {
    return subscribePecoFenceChanges(cb);
  }
  return () => {};
}

export async function onWindowModeChanged(cb: (mode: WindowMode) => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<{ mode: WindowMode }>('window:mode_changed', (event) => {
    cb(event.payload.mode);
  });
}

export async function onOpenSettings(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen('ui:open_settings', () => cb());
}

export async function onSettingsChanged(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen('settings:changed', () => cb());
}

export interface ReminderNotificationPayload {
  id: string;
  title: string;
  body: string;
  link: string;
  kind: 'task' | 'meeting';
}

export async function sendTestNotification(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>('send_test_notification');
    return;
  }
  window.dispatchEvent(
    new CustomEvent<ReminderNotificationPayload>('preview:reminder', {
      detail: {
        id: `test-${Date.now()}`,
        title: '测试提醒',
        body: '通知提醒工作正常！会议或待办临近时将按此方式提醒你。',
        link: '',
        kind: 'meeting',
      },
    }),
  );
}

export async function onReminderTriggered(
  cb: (payload: ReminderNotificationPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    const handler = (e: Event) => {
      const detail = (e as CustomEvent<ReminderNotificationPayload>).detail;
      if (detail) cb(detail);
    };
    window.addEventListener('preview:reminder', handler);
    return () => window.removeEventListener('preview:reminder', handler);
  }
  return listen<ReminderNotificationPayload>('reminder:triggered', (event) => {
    cb(event.payload);
  });
}

export async function onPluginsChanged(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen('plugins:changed', () => cb());
}

// Browser preview mock state for plugins
let previewPlugins: PluginSummary[] = [
  {
    manifest: {
      apiVersion: 1,
      id: 'corp-meeting-demo',
      name: '公司内网会议（示例）',
      nameEn: 'Corp Intranet Meetings (Demo)',
      version: '1.0.0',
      description: '从公司内网会议接口拉取日程并自动转换为会议待办',
      descriptionEn: 'Fetch meetings from internal company portal and sync as meetings',
      author: 'DesktopCalendar',
      entry: 'index.js',
      permissions: {
        network: ['https://meeting.corp.internal/*'],
      },
      defaults: {
        pollIntervalMinutes: 15,
        windowPastDays: 7,
        windowFutureDays: 30,
        showInTodos: true,
      },
      configSchema: [
        {
          key: 'baseUrl',
          type: 'string',
          label: '内网服务地址',
          labelEn: 'Portal Base URL',
          placeholder: 'https://meeting.corp.internal',
          placeholderEn: 'https://meeting.corp.internal',
          required: true,
        },
        {
          key: 'cookie',
          type: 'secret',
          label: '登录凭据',
          labelEn: 'Auth Credential',
          placeholder: 'SESSION=...',
          placeholderEn: 'SESSION=...',
          required: true,
        },
        {
          key: 'includeOptional',
          type: 'boolean',
          label: '包含可选参会',
          labelEn: 'Include Optional Meetings',
          default: true,
        },
      ],
    },
    sourceCount: 0,
    wildcardNetwork: false,
  },
];

function previewPluginListResponse(): PluginListResponse {
  const plugins = previewPlugins.map((p) => ({
    ...p,
    sourceCount: previewSources.filter(
      (s) => s.source_type === 'plugin' && s.config_json?.plugin_id === p.manifest.id,
    ).length,
  }));
  return {
    plugins,
    errors: [],
    pluginsDir: '~/Library/Application Support/DesktopCalendar/plugins',
  };
}

export async function listPlugins(): Promise<PluginListResponse> {
  if (isTauriRuntime()) {
    return invoke<PluginListResponse>('list_plugins');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<PluginListResponse>('list_plugins');
  }
  return previewPluginListResponse();
}

export async function reloadPlugins(): Promise<PluginListResponse> {
  if (isTauriRuntime()) {
    return invoke<PluginListResponse>('reload_plugins');
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<PluginListResponse>('reload_plugins');
  }
  return previewPluginListResponse();
}

export interface PluginPackageInput {
  path?: string;
  zipBytes?: number[];
}

export async function inspectPluginPackage(
  input: PluginPackageInput,
): Promise<PluginInspectResult> {
  if (isTauriRuntime()) {
    return invoke<PluginInspectResult>('inspect_plugin_package', { input });
  }
  const demo = previewPlugins[0].manifest;
  return {
    manifest: demo,
    isUpgrade: true,
    existingVersion: demo.version,
    wildcardNetwork: false,
  };
}

export async function installPluginPackage(
  input: PluginPackageInput,
): Promise<PluginListResponse> {
  if (isTauriRuntime()) {
    return invoke<PluginListResponse>('install_plugin_package', { input });
  }
  return previewPluginListResponse();
}

export async function uninstallPlugin(
  pluginId: string,
  deleteSources: boolean,
): Promise<PluginListResponse> {
  if (isTauriRuntime()) {
    return invoke<PluginListResponse>('uninstall_plugin', {
      input: { pluginId, deleteSources },
    });
  }
  previewPlugins = previewPlugins.filter((p) => p.manifest.id !== pluginId);
  if (deleteSources) {
    previewSources = previewSources.filter(
      (s) => !(s.source_type === 'plugin' && s.config_json?.plugin_id === pluginId),
    );
  }
  return previewPluginListResponse();
}

export async function openPluginsDir(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('open_plugins_dir');
  }
}

export async function openPecoFencePluginDir(): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>('open_pecofence_plugin_dir');
  }
  return 'dist-pecofence';
}

export interface TestPluginSourceInput {
  pluginId: string;
  sourceId?: string;
  pluginConfig: Record<string, unknown>;
  windowPastDays?: number;
  windowFutureDays?: number;
  allowInsecureTls?: boolean;
}

export async function testPluginSource(
  input: TestPluginSourceInput,
): Promise<PluginTestRunOutput> {
  if (isTauriRuntime()) {
    return invoke<PluginTestRunOutput>('test_plugin_source', { input });
  }
  const now = Math.floor(Date.now() / 1000);
  return {
    ok: true,
    message: 'OK (2 items)',
    usedDryRunSync: true,
    mode: 'full',
    totalItems: 2,
    previewItems: [
      {
        external_id: 'demo-1',
        title: '研发周会',
        notes: '3F 会议室 A',
        link: 'https://meeting.corp.internal/room/1',
        kind: 'meeting',
        schedule: { kind: 'timed', start_at: now + 3600, end_at: now + 7200 },
        important: null,
        urgent: null,
      },
      {
        external_id: 'demo-2',
        title: '季度评审同步',
        notes: '线上会议',
        link: '',
        kind: 'meeting',
        schedule: { kind: 'timed', start_at: now + 10800, end_at: now + 14400 },
        important: null,
        urgent: null,
      },
    ],
    logs: [
      {
        timestamp: now,
        level: 'info',
        message: 'Fetched 2 meetings from portal (credential: [REDACTED])',
      },
    ],
  };
}

export async function getPluginSourceLogs(sourceId: string): Promise<PluginLogEntry[]> {
  if (isTauriRuntime()) {
    return invoke<PluginLogEntry[]>('get_plugin_source_logs', { sourceId });
  }
  if (isPecoFenceRuntime()) {
    return pecofenceInvoke<PluginLogEntry[]>('get_plugin_source_logs', { sourceId });
  }
  return [
    {
      timestamp: Math.floor(Date.now() / 1000) - 120,
      level: 'info',
      message: 'Synced 2 meetings successfully',
    },
  ];
}
