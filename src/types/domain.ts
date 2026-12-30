export type TodoKind = 'task' | 'meeting';
export type Quadrant = 'Q1' | 'Q2' | 'Q3' | 'Q4';
export type RemindMinutes = 0 | 5 | 10 | 15 | 30 | 60;
export type WindowMode = 'desktop' | 'floating';
export type ThemeMode = 'light' | 'dark' | 'system';
export type Locale = 'zh-CN' | 'en-US';
export type FontFamilyId = string;
export interface SystemFont {
  family: string;
  label: string;
}
export type SourceType = 'ics' | 'http_pull' | 'local_push' | 'outlook_local' | 'plugin';

export type ConfigFieldType = 'string' | 'secret' | 'number' | 'boolean' | 'select' | 'textarea';

export interface ConfigFieldOption {
  value: string;
  label: string;
  labelEn?: string;
}

export interface ConfigFieldSchema {
  key: string;
  type: ConfigFieldType;
  label: string;
  labelEn?: string;
  placeholder?: string;
  placeholderEn?: string;
  description?: string;
  descriptionEn?: string;
  required?: boolean;
  default?: string | number | boolean | null;
  options?: ConfigFieldOption[];
}

export interface PluginDefaults {
  pollIntervalMinutes: number;
  windowPastDays: number;
  windowFutureDays: number;
  showInTodos: boolean;
}

export interface PluginPermissions {
  network: string[];
}

export interface PluginManifest {
  apiVersion: number;
  id: string;
  name: string;
  nameEn: string;
  version: string;
  description: string;
  descriptionEn: string;
  author: string;
  entry: string;
  permissions: PluginPermissions;
  defaults: PluginDefaults;
  configSchema: ConfigFieldSchema[];
}

export interface PluginSummary {
  manifest: PluginManifest;
  sourceCount: number;
  wildcardNetwork: boolean;
}

export interface PluginLoadError {
  dirName: string;
  error: string;
}

export interface PluginListResponse {
  plugins: PluginSummary[];
  errors: PluginLoadError[];
  pluginsDir: string;
}

export interface PluginInspectResult {
  manifest: PluginManifest;
  isUpgrade: boolean;
  existingVersion: string | null;
  wildcardNetwork: boolean;
}

export interface PluginLogEntry {
  timestamp: number;
  level: string;
  message: string;
  data?: unknown;
}

export interface PluginPreviewItem {
  external_id: string;
  title: string;
  notes: string;
  link: string;
  kind: TodoKind;
  schedule: Schedule;
  important: boolean | null;
  urgent: boolean | null;
}

export interface PluginTestRunOutput {
  ok: boolean;
  message: string;
  usedDryRunSync: boolean;
  mode: string | null;
  totalItems: number;
  previewItems: PluginPreviewItem[];
  logs: PluginLogEntry[];
}

export const SECRET_MASK_SENTINEL = '__SECRET_SET__';

export interface PlatformCapabilities {
  os: string;
  outlook_local_available: boolean;
}

export type Schedule =
  | { kind: 'none' }
  | { kind: 'all_day'; start_date: string; end_date: string }
  | { kind: 'timed'; start_at: number; end_at: number | null };

export type RecurrenceFreq = 'daily' | 'weekdays' | 'weekly' | 'monthly' | 'yearly';

export interface RecurrenceRule {
  freq: RecurrenceFreq;
  interval: number;
  weekdays: number[];
  until_date: string | null;
}

export interface TodoLink {
  label: string;
  url: string;
  is_primary?: boolean;
}

export interface Todo {
  id: string;
  parent_id: string | null;
  title: string;
  notes: string;
  link: string;
  links?: TodoLink[];
  kind: TodoKind;
  important: boolean;
  urgent: boolean;
  schedule: Schedule;
  recurrence: RecurrenceRule | null;
  remind_before_minutes: RemindMinutes | null;
  completed_at: number | null;
  source_id: string | null;
  external_id: string | null;
  sort_order: number;
  created_at: number;
  updated_at: number;
}

export interface CreateTodoInput {
  parent_id?: string | null;
  title: string;
  notes?: string;
  link?: string;
  links?: TodoLink[];
  kind?: TodoKind;
  important?: boolean;
  urgent?: boolean;
  schedule?: Schedule;
  recurrence?: RecurrenceRule | null;
  remind_before_minutes?: RemindMinutes | null;
}

export interface UpdateTodoInput {
  id: string;
  parent_id?: string | null;
  title?: string;
  notes?: string;
  link?: string;
  links?: TodoLink[];
  kind?: TodoKind;
  important?: boolean;
  urgent?: boolean;
  schedule?: Schedule;
  recurrence?: RecurrenceRule | null;
  remind_before_minutes?: RemindMinutes | null;
}

export interface SourceView {
  id: string;
  name: string;
  source_type: SourceType;
  enabled: boolean;
  config_json: Record<string, unknown>;
  last_sync_at: number | null;
  last_sync_status: 'ok' | 'error' | null;
  last_sync_error: string | null;
}

export type CalendarMode = 'month' | 'week' | 'three_day' | 'day';

export interface WindowSettings {
  mode: WindowMode;
  x: number | null;
  y: number | null;
  width: number;
  height: number;
  desktop_x?: number | null;
  desktop_y?: number | null;
  desktop_width?: number | null;
  desktop_height?: number | null;
  opacity: number;
  locked: boolean;
  split_ratio: number;
  left_collapsed: boolean;
  right_collapsed: boolean;
  left_tab: 'quadrant' | 'list';
  calendar_view: CalendarMode;
  theme_mode: ThemeMode;
  light_theme: string;
  dark_theme: string;
  locale: Locale;
  font_family: FontFamilyId;
  font_size: number;
}

export interface ReminderSettings {
  default_meeting_minutes: RemindMinutes | null;
  default_task_minutes: RemindMinutes | null;
}

export interface GeneralSettings {
  autostart: boolean;
  global_shortcut: string;
  start_minimized_to_tray?: boolean;
}

export interface LocalPushSettings {
  enabled: boolean;
  port: number;
  token: string;
}

export type ProxyMode = 'system' | 'custom' | 'direct';

export interface ProxyScopes {
  updates: boolean;
  feeds: boolean;
  plugins: boolean;
  ai: boolean;
}

export interface ProxySettings {
  mode: ProxyMode;
  url: string;
  scopes: ProxyScopes;
}

export type SyncRuleField = 'title' | 'notes' | 'link' | 'any';
export type SyncRuleMatchMode = 'contains' | 'regex';
export type SyncRuleKindFilter = 'all' | 'meeting' | 'task';
export type SyncRuleRemindAction =
  | { mode: 'default' }
  | { mode: 'none' }
  | { mode: 'minutes'; minutes: RemindMinutes };

export interface SyncRule {
  id: string;
  name: string;
  enabled: boolean;
  source_id: string | null;
  kind_filter: SyncRuleKindFilter;
  match_field: SyncRuleField;
  match_mode: SyncRuleMatchMode;
  pattern: string;
  quadrant: Quadrant | null;
  remind_action: SyncRuleRemindAction;
}

export interface ApplySyncRulesReport {
  matched: number;
  updated: number;
}

export interface AiSettings {
  base_url: string;
  api_key: string;
  model: string;
  report_prompt: string;
}

export interface AppSettings {
  window: WindowSettings;
  reminders: ReminderSettings;
  general: GeneralSettings;
  local_push: LocalPushSettings;
  proxy: ProxySettings;
  sync_rules: SyncRule[];
  ai: AiSettings;
}

export function getTodoLinks(todo: Pick<Todo, 'link' | 'links'>): TodoLink[] {
  if (Array.isArray(todo.links) && todo.links.length > 0) {
    const valid = todo.links.filter((l) => l && typeof l.url === 'string' && l.url.trim().length > 0);
    if (valid.length === 0) return [];
    const primaryIdx = valid.findIndex((l) => l.is_primary);
    const resolvedIdx =
      primaryIdx >= 0
        ? primaryIdx
        : Math.max(
            0,
            valid.findIndex((l) => l.url.trim() === (todo.link?.trim() ?? '')),
          );
    return valid.map((l, idx) => ({ ...l, is_primary: idx === resolvedIdx }));
  }
  const single = todo.link?.trim() ?? '';
  return single ? [{ label: '', url: single, is_primary: true }] : [];
}

export function formatLinkLabel(link: TodoLink): string {
  const label = link.label?.trim();
  if (label) return label;
  try {
    const parsed = new URL(link.url);
    return parsed.hostname.replace(/^www\./, '');
  } catch {
    return link.url;
  }
}

export function deriveQuadrant(todo: Pick<Todo, 'important' | 'urgent'>): Quadrant {
  if (todo.important && todo.urgent) return 'Q1';
  if (todo.important && !todo.urgent) return 'Q2';
  if (!todo.important && todo.urgent) return 'Q3';
  return 'Q4';
}

export function quadrantRank(q: Quadrant): number {
  switch (q) {
    case 'Q1':
      return 1;
    case 'Q2':
      return 2;
    case 'Q3':
      return 3;
    case 'Q4':
      return 4;
  }
}

export function quadrantFlags(q: Quadrant): { important: boolean; urgent: boolean } {
  switch (q) {
    case 'Q1':
      return { important: true, urgent: true };
    case 'Q2':
      return { important: true, urgent: false };
    case 'Q3':
      return { important: false, urgent: true };
    case 'Q4':
      return { important: false, urgent: false };
  }
}

export function formatLocalDate(date: Date): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

export function formatTimeHm(unixSec: number): string {
  const d = new Date(unixSec * 1000);
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

export function sourceShowsInTodos(src: Pick<SourceView, 'source_type' | 'config_json'>): boolean {
  if (typeof src.config_json?.show_in_todos === 'boolean') {
    return src.config_json.show_in_todos;
  }
  return src.source_type !== 'ics';
}
