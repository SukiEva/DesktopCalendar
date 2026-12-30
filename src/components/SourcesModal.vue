<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import {
  Bell,
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  Download,
  FileText,
  Globe,
  Info,
  Monitor,
  Moon,
  Palette,
  Pencil,
  Plus,
  Puzzle,
  RefreshCw,
  Search,
  Settings2,
  SlidersHorizontal,
  Sun,
  Terminal,
  Trash2,
  Type,
  Upload,
  Video,
  X,
} from 'lucide-vue-next';
import InfoTooltip from '@/components/InfoTooltip.vue';
import PluginConfigForm from '@/components/PluginConfigForm.vue';
import PluginsTab from '@/components/PluginsTab.vue';
import ToggleSwitch from '@/components/ToggleSwitch.vue';
import {
  BUILTIN_ICS_PRESETS,
  FEATURED_ICS_PRESETS,
  getIcsPresetDesc,
  getIcsPresetName,
  type BuiltinIcsPreset,
} from '@/data/icsPresets';
import { t } from '@/i18n';
import {
  DARK_THEME_PRESETS,
  LIGHT_THEME_PRESETS,
  getThemePresetName,
} from '@/themes/presets';
import {
  DEFAULT_FONT_FAMILY,
  DEFAULT_FONT_SIZE,
  MAX_FONT_SIZE,
  MIN_FONT_SIZE,
  buildEditorialFontStack,
  buildFontStack,
} from '@/themes/fonts';
import {
  APP_VERSION,
  GITHUB_ISSUES_URL,
  GITHUB_RELEASES_URL,
  GITHUB_REPO_URL,
  applySyncRulesToExisting,
  checkForUpdates,
  copyTextToClipboard,
  createSource,
  deleteSource,
  exportBackupJson,
  getPlatformCapabilities,
  getPluginSourceLogs,
  getSettings,
  importLocalFile,
  listPlugins,
  listSources,
  listSystemFonts,
  onPluginsChanged,
  onSettingsChanged,
  openExternalUrl,
  openPecoFencePluginDir,
  isPecoFenceRuntime,
  regeneratePushToken,
  restoreBackupJson,
  sendTestNotification,
  testAiConnection,
  triggerSourceSync,
  updateSettings,
  updateSource,
  type UpdateCheckResult,
} from '@/api/tauri';
import {
  sourceShowsInTodos,
  type AppSettings,
  type FontFamilyId,
  type Locale,
  type PlatformCapabilities,
  type PluginListResponse,
  type PluginLogEntry,
  type PluginManifest,
  type PluginSummary,
  type Quadrant,
  type RemindMinutes,
  type SourceType,
  type SourceView,
  type SyncRule,
  type SyncRuleField,
  type SyncRuleKindFilter,
  type SyncRuleMatchMode,
  type SyncRuleRemindAction,
  type SystemFont,
  type ThemeMode,
} from '@/types/domain';

const props = defineProps<{
  open: boolean;
  initialTab?: SettingsTab;
  themeMode: ThemeMode;
  lightTheme: string;
  darkTheme: string;
  fontFamily: FontFamilyId;
  fontSize: number;
  locale: Locale;
}>();

const emit = defineEmits<{
  close: [];
  synced: [];
  'update:themeMode': [mode: ThemeMode];
  'update:lightTheme': [id: string];
  'update:darkTheme': [id: string];
  'update:fontFamily': [id: FontFamilyId];
  'update:fontSize': [size: number];
  'update:locale': [locale: Locale];
}>();

type SettingsTab = 'general' | 'appearance' | 'reminders' | 'sources' | 'plugins' | 'push' | 'about';

const activeTab = ref<SettingsTab>('general');
const sources = ref<SourceView[]>([]);
const pluginData = ref<PluginListResponse>({ plugins: [], errors: [], pluginsDir: '' });
const settings = ref<AppSettings | null>(null);
const platformCaps = ref<PlatformCapabilities>({
  os: 'web',
  outlook_local_available: false,
});
const syncingId = ref<string | null>(null);
const addingPresetId = ref<string | null>(null);
const showAllIcsPresets = ref(false);
const icsPresetSearch = ref('');
const copiedToken = ref(false);
const copiedMcp = ref(false);
const apiSnippetTab = ref<'mcp' | 'http'>('mcp');
const checkingUpdate = ref(false);
const updateResult = ref<UpdateCheckResult | null>(null);
const updateError = ref(false);
const toast = ref('');
let toastTimer: number | null = null;

// New source form
const showAddForm = ref(false);
const importInputRef = ref<HTMLInputElement | null>(null);
const importingFile = ref(false);
const editingSourceId = ref<string | null>(null);
const editingSourceName = ref('');
const renameInputRef = ref<HTMLInputElement[] | null>(null);
const newName = ref('');
const newType = ref<SourceType>('ics');
const newUrl = ref('');
const newAutoSync = ref(true);
const newPollMinutes = ref(15);

// Plugin source creation & inline edit/logs state
const newSourceSelectValue = ref<string>('ics');
const selectedPluginId = ref<string>('');
const newPluginConfig = ref<Record<string, unknown>>({});
const newPluginPastDays = ref(7);
const newPluginFutureDays = ref(30);
const newPluginAllowInsecureTls = ref(false);
const newWindowPastDays = ref(7);
const newWindowFutureDays = ref(90);
interface OutlookBodyLinkRule {
  label: string;
  pattern: string;
  is_primary?: boolean;
}

const newOutlookBodyLinkRules = ref<OutlookBodyLinkRule[]>([]);

const configuringSourceId = ref<string | null>(null);
const editPluginConfig = ref<Record<string, unknown>>({});
const editPluginPastDays = ref(7);
const editPluginFutureDays = ref(30);
const editPluginAllowInsecureTls = ref(false);
const savingPluginConfig = ref(false);
const editOutlookBodyLinkRules = ref<OutlookBodyLinkRule[]>([]);
const editOutlookPastDays = ref(7);
const editOutlookFutureDays = ref(90);
const editOutlookPollMinutes = ref(10);
const savingOutlookConfig = ref(false);
const editIcsUrl = ref('');
const editIcsPastDays = ref(7);
const editIcsFutureDays = ref(90);
const editIcsPollMinutes = ref(15);
const savingIcsConfig = ref(false);

function clampWindowDays(val: unknown, min: number, fallback: number, max = 3650): number {
  const num = typeof val === 'number' ? val : Number(val);
  if (val === '' || val === null || val === undefined || !Number.isFinite(num)) {
    return fallback;
  }
  return Math.min(max, Math.max(min, Math.round(num)));
}

function clampPollMinutes(val: unknown, fallback: number): number {
  return clampWindowDays(val, 1, fallback, 1440);
}

const logsSourceId = ref<string | null>(null);
const activeSourceLogs = ref<PluginLogEntry[]>([]);
const loadingLogs = ref(false);

const selectedPluginManifest = computed<PluginManifest | null>(() => {
  if (newType.value !== 'plugin' || !selectedPluginId.value) return null;
  return (
    pluginData.value.plugins.find((p) => p.manifest.id === selectedPluginId.value)?.manifest ??
    null
  );
});

function buildDefaultPluginConfig(manifest: PluginManifest): Record<string, unknown> {
  const cfg: Record<string, unknown> = {};
  for (const field of manifest.configSchema ?? []) {
    if (field.default !== undefined && field.default !== null) {
      cfg[field.key] = field.default;
    } else if (field.type === 'boolean') {
      cfg[field.key] = false;
    } else if (field.type === 'select' && field.options && field.options.length > 0) {
      cfg[field.key] = field.options[0].value;
    } else {
      cfg[field.key] = '';
    }
  }
  return cfg;
}

function handleSourceTypeSelectChange(value: string) {
  newSourceSelectValue.value = value;
  if (value.startsWith('plugin:')) {
    const pid = value.slice('plugin:'.length);
    newType.value = 'plugin';
    selectedPluginId.value = pid;
    const found = pluginData.value.plugins.find((p) => p.manifest.id === pid);
    if (found) {
      newPluginConfig.value = buildDefaultPluginConfig(found.manifest);
      newPollMinutes.value = found.manifest.defaults?.pollIntervalMinutes ?? 15;
      newPluginPastDays.value = found.manifest.defaults?.windowPastDays ?? 7;
      newPluginFutureDays.value = found.manifest.defaults?.windowFutureDays ?? 30;
      newPluginAllowInsecureTls.value = false;
      if (!newName.value.trim()) {
        newName.value =
          props.locale === 'en-US' && found.manifest.nameEn
            ? found.manifest.nameEn
            : found.manifest.name;
      }
    }
  } else {
    newType.value = value as SourceType;
    selectedPluginId.value = '';
  }
}

function handleCreateSourceFromPlugin(plugin: PluginSummary) {
  activeTab.value = 'sources';
  showAddForm.value = true;
  newName.value =
    props.locale === 'en-US' && plugin.manifest.nameEn
      ? plugin.manifest.nameEn
      : plugin.manifest.name;
  handleSourceTypeSelectChange(`plugin:${plugin.manifest.id}`);
}

function findPluginManifestForSource(src: SourceView): PluginManifest | null {
  if (src.source_type !== 'plugin') return null;
  const pid = typeof src.config_json?.plugin_id === 'string' ? src.config_json.plugin_id : '';
  return pluginData.value.plugins.find((p) => p.manifest.id === pid)?.manifest ?? null;
}

function isPluginMissing(src: SourceView): boolean {
  if (src.source_type !== 'plugin') return false;
  if (typeof src.last_sync_error === 'string' && src.last_sync_error.startsWith('PLUGIN_MISSING:')) {
    return true;
  }
  return findPluginManifestForSource(src) === null;
}

function toggleConfigurePluginSource(src: SourceView) {
  if (configuringSourceId.value === src.id) {
    configuringSourceId.value = null;
    return;
  }
  logsSourceId.value = null;
  configuringSourceId.value = src.id;
  const rawCfg = (src.config_json?.plugin_config ?? {}) as Record<string, unknown>;
  editPluginConfig.value = { ...rawCfg };
  editPluginPastDays.value = Number(src.config_json?.window_past_days ?? 7);
  editPluginFutureDays.value = Number(src.config_json?.window_future_days ?? 30);
  editPluginAllowInsecureTls.value = Boolean(src.config_json?.allow_insecure_tls ?? false);
}

async function savePluginSourceConfig(src: SourceView) {
  savingPluginConfig.value = true;
  try {
    await updateSource({
      id: src.id,
      config_json: {
        ...src.config_json,
        plugin_config: editPluginConfig.value,
        window_past_days: editPluginPastDays.value,
        window_future_days: editPluginFutureDays.value,
        allow_insecure_tls: editPluginAllowInsecureTls.value,
      },
    });
    configuringSourceId.value = null;
    await loadAll();
    showToast(t('settings.pluginConfigSaved'));
  } finally {
    savingPluginConfig.value = false;
  }
}

function toggleConfigureOutlookSource(src: SourceView) {
  if (configuringSourceId.value === src.id) {
    configuringSourceId.value = null;
    return;
  }
  logsSourceId.value = null;
  configuringSourceId.value = src.id;
  const rawRules = src.config_json?.body_link_rules;
  if (Array.isArray(rawRules) && rawRules.length > 0) {
    editOutlookBodyLinkRules.value = rawRules.map((r: Record<string, unknown>) => ({
      label: String(r?.label ?? ''),
      pattern: String(r?.pattern ?? ''),
      is_primary: Boolean(r?.is_primary),
    }));
  } else {
    const legacy = String(src.config_json?.body_link_regex ?? '').trim();
    editOutlookBodyLinkRules.value = legacy ? [{ label: '', pattern: legacy, is_primary: false }] : [];
  }
  editOutlookPastDays.value = Number(src.config_json?.window_past_days ?? 7);
  editOutlookFutureDays.value = Number(src.config_json?.window_future_days ?? 90);
  editOutlookPollMinutes.value = Number(src.config_json?.poll_interval_minutes ?? 10);
}

async function saveOutlookSourceConfig(src: SourceView) {
  savingOutlookConfig.value = true;
  try {
    await updateSource({
      id: src.id,
      config_json: {
        ...(src.config_json ?? {}),
        poll_interval_minutes: clampPollMinutes(editOutlookPollMinutes.value, 10),
        window_past_days: clampWindowDays(editOutlookPastDays.value, 0, 7),
        window_future_days: clampWindowDays(editOutlookFutureDays.value, 1, 90),
        body_link_regex: '',
        body_link_rules: editOutlookBodyLinkRules.value
          .map((r) => ({
            label: r.label.trim(),
            pattern: r.pattern.trim(),
            is_primary: Boolean(r.is_primary),
          }))
          .filter((r) => r.pattern.length > 0),
      },
    });
    configuringSourceId.value = null;
    await loadAll();
    showToast(t('settings.outlookConfigSaved'));
  } catch (err) {
    showToast(t('settings.outlookConfigError', { err: String(err) }));
  } finally {
    savingOutlookConfig.value = false;
  }
}

function toggleConfigureIcsSource(src: SourceView) {
  if (configuringSourceId.value === src.id) {
    configuringSourceId.value = null;
    return;
  }
  logsSourceId.value = null;
  configuringSourceId.value = src.id;
  editIcsUrl.value = String(src.config_json?.url ?? '');
  editIcsPastDays.value = Number(src.config_json?.window_past_days ?? 7);
  editIcsFutureDays.value = Number(src.config_json?.window_future_days ?? 90);
  editIcsPollMinutes.value = Number(src.config_json?.poll_interval_minutes ?? 15);
}

async function saveIcsSourceConfig(src: SourceView) {
  const trimmedUrl = editIcsUrl.value.trim();
  if (!trimmedUrl.startsWith('http://') && !trimmedUrl.startsWith('https://')) {
    showToast(t('settings.icsUrlInvalid'));
    return;
  }
  savingIcsConfig.value = true;
  try {
    await updateSource({
      id: src.id,
      config_json: {
        ...(src.config_json ?? {}),
        url: trimmedUrl,
        poll_interval_minutes: clampPollMinutes(editIcsPollMinutes.value, 15),
        window_past_days: clampWindowDays(editIcsPastDays.value, 0, 7),
        window_future_days: clampWindowDays(editIcsFutureDays.value, 1, 90),
      },
    });
    configuringSourceId.value = null;
    await loadAll();
    showToast(t('settings.icsConfigSaved'));
  } catch (err) {
    showToast(t('settings.outlookConfigError', { err: String(err) }));
  } finally {
    savingIcsConfig.value = false;
  }
}

async function togglePluginLogs(src: SourceView) {
  if (logsSourceId.value === src.id) {
    logsSourceId.value = null;
    return;
  }
  configuringSourceId.value = null;
  logsSourceId.value = src.id;
  loadingLogs.value = true;
  try {
    activeSourceLogs.value = await getPluginSourceLogs(src.id);
  } catch {
    activeSourceLogs.value = [];
  } finally {
    loadingLogs.value = false;
  }
}

const NAV_ITEMS = computed<
  Array<{
    id: SettingsTab;
    label: string;
    title: string;
    subtitle: string;
  }>
>(() => [
  {
    id: 'general',
    label: t('settings.tab.general'),
    title: t('settings.tab.general'),
    subtitle: t('settings.tab.generalSub'),
  },
  {
    id: 'appearance',
    label: t('settings.tab.appearance'),
    title: t('settings.tab.appearance'),
    subtitle: t('settings.tab.appearanceSub'),
  },
  {
    id: 'reminders',
    label: t('settings.tab.reminders'),
    title: t('settings.tab.reminders'),
    subtitle: t('settings.tab.remindersSub'),
  },
  {
    id: 'sources',
    label: t('settings.tab.sources'),
    title: t('settings.tab.sources'),
    subtitle: t('settings.tab.sourcesSub'),
  },
  {
    id: 'plugins',
    label: t('settings.tabPlugins'),
    title: t('settings.tabPluginsTitle'),
    subtitle: t('settings.tabPluginsSub'),
  },
  {
    id: 'push',
    label: t('settings.tab.push'),
    title: t('settings.tab.pushTitle'),
    subtitle: t('settings.tab.pushSub'),
  },
  {
    id: 'about',
    label: t('settings.tab.about'),
    title: t('settings.tab.about'),
    subtitle: t('settings.tab.aboutSub'),
  },
]);

const REMIND_OPTIONS = computed<Array<{ value: RemindMinutes | null; label: string }>>(() => [
  { value: null, label: t('editor.remindNone') },
  { value: 0, label: t('editor.remind0') },
  { value: 5, label: t('editor.remind5') },
  { value: 10, label: t('editor.remind10') },
  { value: 15, label: t('editor.remind15') },
  { value: 30, label: t('editor.remind30') },
  { value: 60, label: t('editor.remind60') },
]);

function showToast(msg: string) {
  toast.value = msg;
  if (toastTimer !== null) window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    toast.value = '';
  }, 2600);
}

async function loadAll() {
  const [srcList, cfg, plugs] = await Promise.all([
    listSources(),
    getSettings(),
    listPlugins(),
  ]);
  sources.value = srcList;
  settings.value = cfg;
  pluginData.value = plugs;
}

let unlistenSettingsChanged: (() => void) | null = null;
let unlistenPluginsChanged: (() => void) | null = null;

onMounted(async () => {
  platformCaps.value = await getPlatformCapabilities();
  unlistenSettingsChanged = await onSettingsChanged(() => {
    if (props.open) {
      void loadAll();
    }
  });
  unlistenPluginsChanged = await onPluginsChanged(() => {
    if (props.open) {
      void loadAll();
    }
  });
});

onUnmounted(() => {
  unlistenSettingsChanged?.();
  unlistenPluginsChanged?.();
});

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      toast.value = '';
      showAddForm.value = false;
      if (props.initialTab) {
        activeTab.value = props.initialTab;
      }
      loadAll();
    }
  },
  { immediate: true },
);

const testingAi = ref(false);
const backupInputRef = ref<HTMLInputElement | null>(null);
const exportingBackup = ref(false);
const restoringBackup = ref(false);

async function handleExportBackup() {
  if (exportingBackup.value) return;
  exportingBackup.value = true;
  try {
    const json = await exportBackupJson();
    const now = new Date();
    const dateStr = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
    const blob = new Blob([json], { type: 'application/json;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `desktop-calendar-backup-${dateStr}.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
    showToast(t('settings.backupExported'));
  } catch (err) {
    showToast(t('settings.backupError', { err: String(err) }));
  } finally {
    exportingBackup.value = false;
  }
}

function triggerRestoreBackupPicker() {
  backupInputRef.value?.click();
}

async function handleRestoreBackupSelected(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file || restoringBackup.value) return;
  if (!window.confirm(t('settings.backupRestoreConfirm'))) return;

  restoringBackup.value = true;
  try {
    const text = await file.text();
    const report = await restoreBackupJson(text);
    await loadAll();
    emit('synced');
    showToast(
      t('settings.backupRestored', {
        todos: report.todos_restored,
        sources: report.sources_restored,
      }),
    );
  } catch (err) {
    const msg =
      typeof err === 'object' && err !== null && 'message' in err
        ? String((err as { message: unknown }).message)
        : String(err);
    showToast(t('settings.backupError', { err: msg }));
  } finally {
    restoringBackup.value = false;
  }
}

async function handleSaveAiSettings() {
  if (!settings.value) return;
  try {
    await persistSettings(t('settings.aiSaved'));
  } catch (err) {
    showToast(t('settings.outlookConfigError', { err: String(err) }));
  }
}

async function handleTestAiConnection() {
  if (!settings.value || testingAi.value) return;
  testingAi.value = true;
  try {
    await testAiConnection(settings.value.ai);
    showToast(t('settings.aiTestOk'));
  } catch (err) {
    const msg =
      typeof err === 'object' && err !== null && 'message' in err
        ? String((err as { message: unknown }).message)
        : String(err);
    showToast(t('settings.aiTestFail', { err: msg }));
  } finally {
    testingAi.value = false;
  }
}

const testingNotification = ref(false);
const applyingSyncRules = ref(false);
const showRuleForm = ref(false);
const editingRuleId = ref<string | null>(null);
const ruleName = ref('');
const ruleSourceId = ref<string>('');
const ruleKindFilter = ref<SyncRuleKindFilter>('all');
const ruleMatchField = ref<SyncRuleField>('title');
const ruleMatchMode = ref<SyncRuleMatchMode>('contains');
const rulePattern = ref('');
const ruleQuadrant = ref<'' | Quadrant>('Q1');
const ruleRemindValue = ref<string>('default');

function resetRuleForm() {
  editingRuleId.value = null;
  ruleName.value = '';
  ruleSourceId.value = '';
  ruleKindFilter.value = 'all';
  ruleMatchField.value = 'title';
  ruleMatchMode.value = 'contains';
  rulePattern.value = '';
  ruleQuadrant.value = 'Q1';
  ruleRemindValue.value = 'default';
}

function openAddRuleForm() {
  resetRuleForm();
  showRuleForm.value = true;
}

function openEditRuleForm(rule: SyncRule) {
  editingRuleId.value = rule.id;
  ruleName.value = rule.name;
  ruleSourceId.value = rule.source_id ?? '';
  ruleKindFilter.value = rule.kind_filter;
  ruleMatchField.value = rule.match_field;
  ruleMatchMode.value = rule.match_mode;
  rulePattern.value = rule.pattern;
  ruleQuadrant.value = rule.quadrant ?? '';
  if (rule.remind_action.mode === 'default') {
    ruleRemindValue.value = 'default';
  } else if (rule.remind_action.mode === 'none') {
    ruleRemindValue.value = 'none';
  } else {
    ruleRemindValue.value = String(rule.remind_action.minutes);
  }
  showRuleForm.value = true;
}

function parseRuleRemindValue(val: string): SyncRuleRemindAction {
  if (val === 'default') return { mode: 'default' };
  if (val === 'none') return { mode: 'none' };
  return { mode: 'minutes', minutes: Number(val) as RemindMinutes };
}

async function saveSyncRuleForm() {
  if (!settings.value) return;
  const pattern = rulePattern.value.trim();
  if (!pattern) {
    showToast(t('settings.syncRulesPatternRequired'));
    return;
  }
  const remindAction = parseRuleRemindValue(ruleRemindValue.value);
  if (!ruleQuadrant.value && remindAction.mode === 'default') {
    showToast(t('settings.syncRulesActionRequired'));
    return;
  }

  const nextRules = [...(settings.value.sync_rules ?? [])];
  const existingIdx = editingRuleId.value
    ? nextRules.findIndex((r) => r.id === editingRuleId.value)
    : -1;
  const entry: SyncRule = {
    id: editingRuleId.value ?? `rule_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
    name: ruleName.value.trim(),
    enabled: existingIdx >= 0 ? nextRules[existingIdx].enabled : true,
    source_id: ruleSourceId.value || null,
    kind_filter: ruleKindFilter.value,
    match_field: ruleMatchField.value,
    match_mode: ruleMatchMode.value,
    pattern,
    quadrant: ruleQuadrant.value || null,
    remind_action: remindAction,
  };

  if (existingIdx >= 0) {
    nextRules[existingIdx] = entry;
  } else {
    nextRules.push(entry);
  }

  const prevRules = settings.value.sync_rules ?? [];
  settings.value.sync_rules = nextRules;
  try {
    await persistSettings(t('settings.syncRulesSaved'));
    showRuleForm.value = false;
    resetRuleForm();
  } catch (err) {
    settings.value.sync_rules = prevRules;
    showToast(t('settings.outlookConfigError', { err: String(err) }));
  }
}

async function toggleSyncRuleEnabled(ruleId: string) {
  if (!settings.value) return;
  settings.value.sync_rules = (settings.value.sync_rules ?? []).map((r) =>
    r.id === ruleId ? { ...r, enabled: !r.enabled } : r,
  );
  await persistSettings(t('settings.syncRulesSaved'));
}

async function moveSyncRule(index: number, delta: -1 | 1) {
  if (!settings.value) return;
  const list = [...(settings.value.sync_rules ?? [])];
  const target = index + delta;
  if (target < 0 || target >= list.length) return;
  [list[index], list[target]] = [list[target], list[index]];
  settings.value.sync_rules = list;
  await persistSettings(t('settings.syncRulesSaved'));
}

async function deleteSyncRule(ruleId: string) {
  if (!settings.value) return;
  settings.value.sync_rules = (settings.value.sync_rules ?? []).filter((r) => r.id !== ruleId);
  if (editingRuleId.value === ruleId) {
    showRuleForm.value = false;
    resetRuleForm();
  }
  await persistSettings(t('settings.syncRulesSaved'));
}

async function handleApplySyncRulesToExisting() {
  if (applyingSyncRules.value) return;
  applyingSyncRules.value = true;
  try {
    const report = await applySyncRulesToExisting();
    showToast(
      t('settings.syncRulesApplied', {
        matched: report.matched,
        updated: report.updated,
      }),
    );
    if (report.updated > 0) {
      emit('synced');
    }
  } catch (err) {
    showToast(t('settings.outlookConfigError', { err: String(err) }));
  } finally {
    applyingSyncRules.value = false;
  }
}

function formatSyncRuleSourceName(sourceId: string | null): string {
  if (!sourceId) return t('settings.syncRulesAllSources');
  return sources.value.find((s) => s.id === sourceId)?.name ?? sourceId;
}

function formatSyncRuleField(field: SyncRuleField): string {
  switch (field) {
    case 'title':
      return t('settings.syncRulesFieldTitle');
    case 'notes':
      return t('settings.syncRulesFieldNotes');
    case 'link':
      return t('settings.syncRulesFieldLink');
    case 'any':
      return t('settings.syncRulesFieldAny');
  }
}

function formatSyncRuleRemind(action: SyncRuleRemindAction): string {
  if (action.mode === 'default') return '';
  if (action.mode === 'none') return t('editor.remindNone');
  return REMIND_OPTIONS.value.find((o) => o.value === action.minutes)?.label ?? `${action.minutes}m`;
}

async function handleTestNotification() {
  if (testingNotification.value) return;
  testingNotification.value = true;
  try {
    await sendTestNotification();
    showToast(t('toast.testNotificationSent'));
  } catch (err) {
    showToast(t('toast.testNotificationFailed', { err: String(err) }));
  } finally {
    testingNotification.value = false;
  }
}

async function persistSettings(successMsg = t('toast.saved')) {
  if (!settings.value) return;
  settings.value.window.theme_mode = props.themeMode;
  settings.value.window.light_theme = props.lightTheme;
  settings.value.window.dark_theme = props.darkTheme;
  settings.value.window.font_family = props.fontFamily;
  settings.value.window.font_size = props.fontSize;
  settings.value.window.locale = props.locale;
  settings.value = await updateSettings(settings.value);
  showToast(successMsg);
}

async function saveProxySettings() {
  if (!settings.value) return;
  try {
    await persistSettings(t('settings.proxySaved'));
  } catch (err) {
    showToast(t('settings.proxySaveError', { err: String(err) }));
  }
}

async function setProxyMode(mode: 'system' | 'custom' | 'direct') {
  if (!settings.value) return;
  settings.value.proxy.mode = mode;
  // When switching to custom with an empty URL, wait for the user to enter a URL and click Apply
  if (mode === 'custom' && !settings.value.proxy.url.trim()) {
    return;
  }
  await saveProxySettings();
}

async function toggleProxyScope(key: 'updates' | 'feeds' | 'plugins' | 'ai') {
  if (!settings.value) return;
  settings.value.proxy.scopes[key] = !settings.value.proxy.scopes[key];
  if (settings.value.proxy.mode === 'custom' && !settings.value.proxy.url.trim()) {
    return;
  }
  await saveProxySettings();
}

function selectedLightName(): string {
  const preset = LIGHT_THEME_PRESETS.find((p) => p.id === props.lightTheme);
  return preset ? getThemePresetName(preset, props.locale) : '';
}

function selectedDarkName(): string {
  const preset = DARK_THEME_PRESETS.find((p) => p.id === props.darkTheme);
  return preset ? getThemePresetName(preset, props.locale) : '';
}

const systemFonts = ref<SystemFont[]>([]);
const loadingFonts = ref(false);
const fontsLoaded = ref(false);
const fontDropdownOpen = ref(false);
const fontSearchQuery = ref('');
const fontSearchInputRef = ref<HTMLInputElement | null>(null);

async function ensureSystemFontsLoaded() {
  if (fontsLoaded.value || loadingFonts.value) return;
  loadingFonts.value = true;
  try {
    systemFonts.value = await listSystemFonts();
    fontsLoaded.value = true;
  } finally {
    loadingFonts.value = false;
  }
}

watch(
  () => [props.open, activeTab.value] as const,
  ([isOpen, tab]) => {
    if (isOpen && tab === 'appearance') {
      void ensureSystemFontsLoaded();
    }
    if (!isOpen || tab !== 'appearance') {
      fontDropdownOpen.value = false;
    }
  },
  { immediate: true },
);

const activeFontStack = computed(() => buildFontStack(props.fontFamily));
const activeEditorialStack = computed(() => buildEditorialFontStack(props.fontFamily));

const activeFontDisplayName = computed(() => {
  if (!props.fontFamily || props.fontFamily === DEFAULT_FONT_FAMILY) {
    return t('settings.fontSystemDefault');
  }
  const found = systemFonts.value.find((f) => f.family === props.fontFamily);
  if (found && found.label !== found.family) {
    return `${found.label} (${found.family})`;
  }
  return props.fontFamily;
});

const filteredSystemFonts = computed(() => {
  const q = fontSearchQuery.value.trim().toLowerCase();
  if (!q) return systemFonts.value;
  return systemFonts.value.filter(
    (f) => f.family.toLowerCase().includes(q) || f.label.toLowerCase().includes(q),
  );
});

async function toggleFontDropdown() {
  fontDropdownOpen.value = !fontDropdownOpen.value;
  if (fontDropdownOpen.value) {
    await ensureSystemFontsLoaded();
    await nextTick();
    fontSearchInputRef.value?.focus();
  }
}

function selectFontFamily(family: FontFamilyId) {
  emit('update:fontFamily', family);
  fontDropdownOpen.value = false;
  fontSearchQuery.value = '';
}

function handleFontSizeInput(e: Event) {
  const val = Number((e.target as HTMLInputElement).value);
  emit('update:fontSize', val);
}

function resetTypography() {
  emit('update:fontFamily', DEFAULT_FONT_FAMILY);
  emit('update:fontSize', DEFAULT_FONT_SIZE);
  fontDropdownOpen.value = false;
  fontSearchQuery.value = '';
}

async function toggleAutostart() {
  if (!settings.value) return;
  settings.value.general.autostart = !settings.value.general.autostart;
  await persistSettings(
    settings.value.general.autostart ? t('toast.autostartOn') : t('toast.autostartOff'),
  );
}

async function toggleStartMinimizedToTray() {
  if (!settings.value) return;
  settings.value.general.start_minimized_to_tray = !settings.value.general.start_minimized_to_tray;
  await persistSettings(
    settings.value.general.start_minimized_to_tray
      ? t('toast.startMinimizedOn')
      : t('toast.startMinimizedOff'),
  );
}

async function handleToggleLocalPush() {
  if (!settings.value) return;
  settings.value.local_push.enabled = !settings.value.local_push.enabled;
  await persistSettings(
    settings.value.local_push.enabled ? t('toast.localServiceOn') : t('toast.localServiceOff'),
  );
}

async function handleRegenerateToken() {
  if (!settings.value) return;
  const token = await regeneratePushToken();
  settings.value = {
    ...settings.value,
    local_push: { ...settings.value.local_push, token },
  };
  showToast(t('toast.tokenReset'));
}

async function handleOpenPecoFencePluginDir() {
  try {
    await openPecoFencePluginDir();
    showToast(t('toast.pecofenceDirOpened'));
  } catch (err) {
    showToast(String(err));
  }
}

async function copyToken() {
  if (!settings.value) return;
  await copyTextToClipboard(settings.value.local_push.token);
  copiedToken.value = true;
  showToast(t('toast.tokenCopied'));
  setTimeout(() => {
    copiedToken.value = false;
  }, 1500);
}

function mcpConfigSnippet(): string {
  if (!settings.value) return '';
  return JSON.stringify(
    {
      mcpServers: {
        'desktop-calendar': {
          url: `http://127.0.0.1:${settings.value.local_push.port}/mcp`,
          headers: {
            Authorization: `Bearer ${settings.value.local_push.token}`,
          },
        },
      },
    },
    null,
    2,
  );
}

async function copyMcpConfig() {
  const snippet = mcpConfigSnippet();
  if (!snippet) return;
  await copyTextToClipboard(snippet);
  copiedMcp.value = true;
  showToast(t('toast.mcpCopied'));
  setTimeout(() => {
    copiedMcp.value = false;
  }, 1500);
}

async function handleAddSource() {
  if (!newName.value.trim()) return;
  const config: Record<string, unknown> =
    newType.value === 'ics'
      ? {
          url: newUrl.value.trim(),
          poll_interval_minutes: newPollMinutes.value,
          window_past_days: clampWindowDays(newWindowPastDays.value, 0, 7),
          window_future_days: clampWindowDays(newWindowFutureDays.value, 1, 90),
          default_important: false,
          default_urgent: false,
          show_in_todos: false,
        }
      : newType.value === 'outlook_local'
        ? {
            poll_interval_minutes: newPollMinutes.value,
            window_past_days: clampWindowDays(newWindowPastDays.value, 0, 7),
            window_future_days: clampWindowDays(newWindowFutureDays.value, 1, 90),
            exclude_declined: true,
            body_link_regex: '',
            body_link_rules: newOutlookBodyLinkRules.value
              .map((r) => ({
                label: r.label.trim(),
                pattern: r.pattern.trim(),
                is_primary: Boolean(r.is_primary),
              }))
              .filter((r) => r.pattern.length > 0),
            default_important: false,
            default_urgent: false,
            show_in_todos: true,
          }
        : newType.value === 'http_pull'
          ? {
              url: newUrl.value.trim(),
              method: 'GET',
              headers: {},
              poll_interval_minutes: newPollMinutes.value,
              default_important: false,
              default_urgent: false,
              show_in_todos: true,
            }
          : newType.value === 'plugin'
            ? {
                plugin_id: selectedPluginId.value,
                plugin_config: newPluginConfig.value,
                poll_interval_minutes: newPollMinutes.value,
                window_past_days: newPluginPastDays.value,
                window_future_days: newPluginFutureDays.value,
                allow_insecure_tls: newPluginAllowInsecureTls.value,
                default_important: false,
                default_urgent: false,
                show_in_todos: selectedPluginManifest.value?.defaults?.showInTodos ?? true,
              }
            : {
                default_important: false,
                default_urgent: false,
                show_in_todos: true,
              };

  try {
    await createSource({
      name: newName.value.trim(),
      source_type: newType.value,
      enabled: newAutoSync.value,
      config_json: config,
    });
  } catch (err) {
    showToast(t('settings.outlookConfigError', { err: String(err) }));
    return;
  }

  newName.value = '';
  newUrl.value = '';
  newWindowPastDays.value = 7;
  newWindowFutureDays.value = 90;
  newOutlookBodyLinkRules.value = [];
  newAutoSync.value = true;
  newSourceSelectValue.value = 'ics';
  newType.value = 'ics';
  selectedPluginId.value = '';
  newPluginConfig.value = {};
  showAddForm.value = false;
  await loadAll();
  emit('synced');
  showToast(t('toast.sourceAdded'));
}

async function handleToggleEnabled(src: SourceView) {
  await updateSource({ id: src.id, enabled: !src.enabled });
  await loadAll();
  emit('synced');
}

async function handleToggleShowInTodos(src: SourceView) {
  const next = !sourceShowsInTodos(src);
  await updateSource({
    id: src.id,
    config_json: {
      ...(src.config_json ?? {}),
      show_in_todos: next,
    },
  });
  await loadAll();
  emit('synced');
}

async function handleDeleteSource(id: string) {
  await deleteSource(id);
  await loadAll();
  emit('synced');
  showToast(t('toast.sourceDeleted'));
}

async function startRenameSource(src: SourceView) {
  editingSourceId.value = src.id;
  editingSourceName.value = src.name;
  await nextTick();
  const el = Array.isArray(renameInputRef.value) ? renameInputRef.value[0] : null;
  el?.focus();
  el?.select();
}

function cancelRenameSource() {
  editingSourceId.value = null;
  editingSourceName.value = '';
}

async function commitRenameSource(src: SourceView) {
  if (editingSourceId.value !== src.id) return;
  const next = editingSourceName.value.trim();
  editingSourceId.value = null;
  editingSourceName.value = '';
  if (!next || next === src.name) return;
  await updateSource({ id: src.id, name: next });
  await loadAll();
  showToast(t('toast.sourceRenamed'));
}

async function handleSyncNow(id: string) {
  syncingId.value = id;
  try {
    const report = await triggerSourceSync(id);
    showToast(
      t('toast.syncDone', {
        created: report.created,
        updated: report.updated,
        deleted: report.deleted,
      }),
    );
    await loadAll();
    emit('synced');
  } catch (err) {
    showToast(t('toast.syncFailed', { err: String(err) }));
    await loadAll();
  } finally {
    syncingId.value = null;
  }
}

const filteredIcsPresets = computed(() => {
  const q = icsPresetSearch.value.trim().toLowerCase();
  if (!q) return BUILTIN_ICS_PRESETS;
  return BUILTIN_ICS_PRESETS.filter(
    (p) =>
      p.name.toLowerCase().includes(q) ||
      p.nameEn.toLowerCase().includes(q) ||
      p.tag.toLowerCase().includes(q) ||
      p.description.toLowerCase().includes(q) ||
      p.descriptionEn.toLowerCase().includes(q),
  );
});

function isPresetSubscribed(preset: BuiltinIcsPreset): boolean {
  return sources.value.some(
    (s) => s.source_type === 'ics' && s.config_json?.url === preset.url,
  );
}

async function handleSubscribePreset(preset: BuiltinIcsPreset) {
  if (addingPresetId.value || isPresetSubscribed(preset)) return;
  addingPresetId.value = preset.id;
  const displayName = getIcsPresetName(preset, props.locale);
  try {
    const created = await createSource({
      name: displayName,
      source_type: 'ics',
      enabled: true,
      config_json: {
        url: preset.url,
        poll_interval_minutes: preset.pollIntervalMinutes,
        window_past_days: preset.windowPastDays,
        window_future_days: preset.windowFutureDays,
        default_important: false,
        default_urgent: false,
        show_in_todos: false,
      },
    });
    await loadAll();
    try {
      const report = await triggerSourceSync(created.id);
      showToast(t('toast.presetSubscribed', { name: displayName, count: report.created }));
      await loadAll();
      emit('synced');
    } catch (err) {
      showToast(t('toast.presetAddedSyncFail', { name: displayName, err: String(err) }));
      await loadAll();
    }
  } finally {
    addingPresetId.value = null;
  }
}

function isLocalImportSource(src: SourceView): boolean {
  return Boolean(src.config_json?.local_import);
}

function sourceTypeLabel(src: SourceView): string {
  if (isLocalImportSource(src)) {
    return t('settings.badgeLocalImport');
  }
  switch (src.source_type) {
    case 'ics':
      return t('settings.badgeIcs');
    case 'http_pull':
      return t('settings.badgeHttpPull');
    case 'outlook_local':
      return t('settings.badgeOutlookLocal');
    case 'local_push':
      return t('settings.badgeLocalPush');
    case 'plugin': {
      const m = findPluginManifestForSource(src);
      if (m) {
        return props.locale === 'en-US' && m.nameEn ? m.nameEn : m.name;
      }
      return t('settings.badgePlugin');
    }
  }
}

function triggerLocalImportPicker() {
  importInputRef.value?.click();
}

async function readFileWithBomDecoding(file: File): Promise<string> {
  const buf = await file.arrayBuffer();
  const bytes = new Uint8Array(buf);
  if (bytes.length >= 2 && bytes[0] === 0xff && bytes[1] === 0xfe) {
    return new TextDecoder('utf-16le').decode(bytes.subarray(2));
  }
  if (bytes.length >= 2 && bytes[0] === 0xfe && bytes[1] === 0xff) {
    return new TextDecoder('utf-16be').decode(bytes.subarray(2));
  }
  return new TextDecoder('utf-8').decode(bytes);
}

async function handleLocalFileSelected(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file || importingFile.value) return;

  const lower = file.name.toLowerCase();
  const format: 'ics' | 'hol' | 'json' = lower.endsWith('.json')
    ? 'json'
    : lower.endsWith('.hol')
      ? 'hol'
      : 'ics';
  const displayName = file.name.replace(/\.(ics|hol|json)$/i, '') || file.name;

  importingFile.value = true;
  try {
    const content = await readFileWithBomDecoding(file);
    const report = await importLocalFile({
      name: displayName,
      format,
      content,
      show_in_todos: format === 'json',
    });
    await loadAll();
    emit('synced');
    showToast(
      t('toast.importDone', {
        name: displayName,
        count: report.created + report.updated,
      }),
    );
  } catch (err) {
    showToast(t('toast.importFailed', { err: String(err) }));
  } finally {
    importingFile.value = false;
  }
}

function currentNavMeta() {
  return NAV_ITEMS.value.find((n) => n.id === activeTab.value) ?? NAV_ITEMS.value[0];
}

async function handleCheckUpdates() {
  if (checkingUpdate.value) return;
  checkingUpdate.value = true;
  updateError.value = false;
  updateResult.value = null;
  try {
    const [res] = await Promise.all([
      checkForUpdates(),
      new Promise((resolve) => window.setTimeout(resolve, 320)),
    ]);
    updateResult.value = res;
    showToast(
      res.has_update
        ? t('settings.about.newVersion', { version: res.latest_version })
        : `${t('settings.about.upToDate')} (v${res.current_version})`,
    );
  } catch {
    updateResult.value = null;
    updateError.value = true;
    showToast(t('settings.about.checkFailed'));
  } finally {
    checkingUpdate.value = false;
  }
}
</script>

<template>
  <Transition name="modal-fade">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-xs"
      :style="{ backgroundColor: 'var(--overlay-bg)' }"
      @click.self="emit('close')"
    >
      <!-- Fixed-size modern sidebar settings modal (680 x 500, never resizes across tabs) -->
      <div
        data-settings-dialog="true"
        class="modal-panel flex h-[500px] max-h-[88vh] w-[680px] max-w-[94vw] overflow-hidden rounded-2xl border border-[var(--border-strong)] bg-[var(--surface)] text-[var(--ink)] shadow-2xl"
      >
      <!-- Left Sidebar Navigation -->
      <aside class="flex w-44 shrink-0 flex-col border-r border-[var(--border)] bg-[var(--surface-subtle)] p-3">
        <div class="mb-3 px-2 pt-1">
          <h3 class="font-editorial text-base font-semibold text-[var(--ink-strong)]">{{ t('settings.title') }}</h3>
        </div>

        <nav class="space-y-1 text-xs">
          <button
            v-for="item in NAV_ITEMS"
            :key="item.id"
            type="button"
            class="flex w-full items-center gap-2.5 rounded-xl px-2.5 py-2 text-left font-medium transition"
            :class="
              activeTab === item.id
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]'
                : 'text-[var(--ink-secondary)] hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]'
            "
            @click="activeTab = item.id"
          >
            <SlidersHorizontal
              v-if="item.id === 'general'"
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <Palette
              v-else-if="item.id === 'appearance'"
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <Bell
              v-else-if="item.id === 'reminders'"
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <Globe
              v-else-if="item.id === 'sources'"
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <Puzzle
              v-else-if="item.id === 'plugins'"
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <Terminal
              v-else-if="item.id === 'push'"
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <Info
              v-else
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <span class="truncate">{{ item.label }}</span>
          </button>
        </nav>
      </aside>

      <!-- Right Content Area -->
      <div class="relative flex min-w-0 flex-1 flex-col bg-[var(--surface)]">
        <header class="flex shrink-0 items-start justify-between border-b border-[var(--border)] px-5 py-3.5">
          <div>
            <h4 class="text-sm font-semibold text-[var(--ink-strong)]">
              {{ currentNavMeta().title }}
            </h4>
            <p class="mt-0.5 text-[11px] text-[var(--ink-muted)]">
              {{ currentNavMeta().subtitle }}
            </p>
          </div>
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
            :title="t('settings.close')"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </header>

        <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4 text-xs">
          <!-- Tab 1: General -->
          <div v-if="activeTab === 'general' && settings" class="space-y-4">
            <section class="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
              <div class="flex items-center justify-between gap-4 px-3.5 py-3">
                <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.language') }}</div>
                <div class="grid w-44 grid-cols-2 gap-1 rounded-xl bg-[var(--recessed)] p-1">
                  <button
                    type="button"
                    class="rounded-lg py-1 text-[11px] font-medium transition"
                    :class="
                      locale === 'zh-CN'
                        ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                        : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                    "
                    @click="emit('update:locale', 'zh-CN')"
                  >
                    中文
                  </button>
                  <button
                    type="button"
                    class="rounded-lg py-1 text-[11px] font-medium transition"
                    :class="
                      locale === 'en-US'
                        ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                        : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                    "
                    @click="emit('update:locale', 'en-US')"
                  >
                    English
                  </button>
                </div>
              </div>

              <div class="flex items-center justify-between px-3.5 py-3">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.autostart') }}</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">{{ t('settings.autostartSub') }}</div>
                </div>
                <ToggleSwitch
                  :model-value="settings.general.autostart"
                  :aria-label="t('settings.autostart')"
                  @update:model-value="toggleAutostart"
                />
              </div>

              <div class="flex items-center justify-between gap-4 px-3.5 py-3">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.startMinimizedToTray') }}</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">{{ t('settings.startMinimizedToTraySub') }}</div>
                </div>
                <ToggleSwitch
                  :model-value="Boolean(settings.general.start_minimized_to_tray)"
                  :aria-label="t('settings.startMinimizedToTray')"
                  @update:model-value="toggleStartMinimizedToTray"
                />
              </div>

              <div class="flex items-center justify-between gap-4 px-3.5 py-3">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.shortcut') }}</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">{{ t('settings.shortcutSub') }}</div>
                </div>
                <div class="flex items-center gap-1.5">
                  <input
                    v-model="settings.general.global_shortcut"
                    type="text"
                    placeholder="CmdOrCtrl+Shift+D"
                    class="w-40 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  />
                  <button
                    type="button"
                    class="rounded-xl bg-[var(--accent)] px-3 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
                    @click="persistSettings(t('toast.shortcutUpdated'))"
                  >
                    {{ t('settings.apply') }}
                  </button>
                </div>
              </div>
            </section>

            <!-- Network Proxy -->
            <section class="space-y-2">
              <div class="flex items-center gap-1 text-[11px] font-semibold text-[var(--ink-secondary)]">
                <span>{{ t('settings.proxyTitle') }}</span>
                <InfoTooltip :text="t('settings.proxyTip')" />
              </div>

              <div class="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
                <div class="flex items-center justify-between gap-4 px-3.5 py-3">
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.proxyMode') }}</div>
                  <div class="grid w-64 grid-cols-3 gap-1 rounded-xl bg-[var(--recessed)] p-1">
                    <button
                      type="button"
                      class="rounded-lg py-1 text-[11px] font-medium transition"
                      :class="
                        settings.proxy.mode === 'system'
                          ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                          : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                      "
                      @click="setProxyMode('system')"
                    >
                      {{ t('settings.proxyModeSystem') }}
                    </button>
                    <button
                      type="button"
                      class="rounded-lg py-1 text-[11px] font-medium transition"
                      :class="
                        settings.proxy.mode === 'custom'
                          ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                          : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                      "
                      @click="setProxyMode('custom')"
                    >
                      {{ t('settings.proxyModeCustom') }}
                    </button>
                    <button
                      type="button"
                      class="rounded-lg py-1 text-[11px] font-medium transition"
                      :class="
                        settings.proxy.mode === 'direct'
                          ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                          : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                      "
                      @click="setProxyMode('direct')"
                    >
                      {{ t('settings.proxyModeDirect') }}
                    </button>
                  </div>
                </div>

                <div
                  v-if="settings.proxy.mode === 'custom'"
                  class="flex items-center justify-between gap-3 px-3.5 py-3"
                >
                  <div class="shrink-0 font-medium text-[var(--ink-strong)]">{{ t('settings.proxyUrl') }}</div>
                  <div class="flex min-w-0 flex-1 items-center justify-end gap-1.5">
                    <input
                      v-model="settings.proxy.url"
                      type="text"
                      :placeholder="t('settings.proxyUrlPlaceholder')"
                      class="min-w-0 flex-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      @keydown.enter.prevent="saveProxySettings"
                    />
                    <button
                      type="button"
                      class="shrink-0 rounded-xl bg-[var(--accent)] px-3 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
                      @click="saveProxySettings"
                    >
                      {{ t('settings.apply') }}
                    </button>
                  </div>
                </div>

                <div
                  v-if="settings.proxy.mode !== 'direct'"
                  class="space-y-2.5 px-3.5 py-3"
                >
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.proxyScopes') }}</div>
                  <div class="grid grid-cols-2 gap-2">
                    <label
                      class="flex cursor-pointer items-center justify-between gap-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-2 text-[11px] text-[var(--ink-secondary)] select-none"
                      @click="toggleProxyScope('updates')"
                    >
                      <span class="truncate">{{ t('settings.proxyScopeUpdates') }}</span>
                      <ToggleSwitch
                        :model-value="settings.proxy.scopes.updates"
                        size="sm"
                        :aria-label="t('settings.proxyScopeUpdates')"
                        @click.stop
                        @update:model-value="toggleProxyScope('updates')"
                      />
                    </label>
                    <label
                      class="flex cursor-pointer items-center justify-between gap-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-2 text-[11px] text-[var(--ink-secondary)] select-none"
                      @click="toggleProxyScope('feeds')"
                    >
                      <span class="truncate">{{ t('settings.proxyScopeFeeds') }}</span>
                      <ToggleSwitch
                        :model-value="settings.proxy.scopes.feeds"
                        size="sm"
                        :aria-label="t('settings.proxyScopeFeeds')"
                        @click.stop
                        @update:model-value="toggleProxyScope('feeds')"
                      />
                    </label>
                    <label
                      class="flex cursor-pointer items-center justify-between gap-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-2 text-[11px] text-[var(--ink-secondary)] select-none"
                      @click="toggleProxyScope('plugins')"
                    >
                      <span class="truncate">{{ t('settings.proxyScopePlugins') }}</span>
                      <ToggleSwitch
                        :model-value="settings.proxy.scopes.plugins"
                        size="sm"
                        :aria-label="t('settings.proxyScopePlugins')"
                        @click.stop
                        @update:model-value="toggleProxyScope('plugins')"
                      />
                    </label>
                    <label
                      class="flex cursor-pointer items-center justify-between gap-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-2 text-[11px] text-[var(--ink-secondary)] select-none"
                      @click="toggleProxyScope('ai')"
                    >
                      <span class="truncate">{{ t('settings.proxyScopeAi') }}</span>
                      <ToggleSwitch
                        :model-value="settings.proxy.scopes.ai"
                        size="sm"
                        :aria-label="t('settings.proxyScopeAi')"
                        @click.stop
                        @update:model-value="toggleProxyScope('ai')"
                      />
                    </label>
                  </div>
                </div>
              </div>
            </section>

            <!-- Data Backup & Restore -->
            <section class="space-y-2">
              <div class="flex items-center gap-1 text-[11px] font-semibold text-[var(--ink-secondary)]">
                <span>{{ t('settings.backupTitle') }}</span>
                <InfoTooltip :text="t('settings.backupTip')" />
              </div>
              <div class="flex items-center justify-between gap-3 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-3.5 py-3">
                <div class="min-w-0">
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.backupHeading') }}</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">{{ t('settings.backupSub') }}</div>
                </div>
                <div class="flex shrink-0 items-center gap-1.5">
                  <input
                    ref="backupInputRef"
                    type="file"
                    accept=".json,application/json"
                    class="hidden"
                    @change="handleRestoreBackupSelected"
                  />
                  <button
                    type="button"
                    :disabled="exportingBackup"
                    class="flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--ink-strong)] transition hover:bg-[var(--recessed)] disabled:opacity-50"
                    @click="handleExportBackup"
                  >
                    <Download class="h-3.5 w-3.5" />
                    <span>{{ t('settings.backupExportBtn') }}</span>
                  </button>
                  <button
                    type="button"
                    :disabled="restoringBackup"
                    class="flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-50"
                    @click="triggerRestoreBackupPicker"
                  >
                    <Upload class="h-3.5 w-3.5" />
                    <span>{{ t('settings.backupRestoreBtn') }}</span>
                  </button>
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 2: Appearance -->
          <div v-else-if="activeTab === 'appearance' && settings" class="space-y-4">
            <!-- Appearance Mode Selector -->
            <section class="space-y-2">
              <span class="flex items-center gap-1 text-[11px] font-semibold text-[var(--ink-secondary)]">
                <span>{{ t('settings.appearanceMode') }}</span>
                <InfoTooltip :text="t('settings.appearanceTip')" />
              </span>
              <div class="grid grid-cols-3 gap-1 rounded-xl bg-[var(--recessed)] p-1">
                <button
                  type="button"
                  class="flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11px] font-medium transition"
                  :class="
                    themeMode === 'light'
                      ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                      : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                  "
                  @click="emit('update:themeMode', 'light')"
                >
                  <Sun class="h-3.5 w-3.5" :class="themeMode === 'light' ? 'text-[var(--accent)]' : ''" />
                  <span>{{ t('app.themeLight') }}</span>
                </button>
                <button
                  type="button"
                  class="flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11px] font-medium transition"
                  :class="
                    themeMode === 'dark'
                      ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                      : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                  "
                  @click="emit('update:themeMode', 'dark')"
                >
                  <Moon class="h-3.5 w-3.5" :class="themeMode === 'dark' ? 'text-[var(--accent)]' : ''" />
                  <span>{{ t('app.themeDark') }}</span>
                </button>
                <button
                  type="button"
                  class="flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11px] font-medium transition"
                  :class="
                    themeMode === 'system'
                      ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                      : 'text-[var(--ink-secondary)] hover:text-[var(--ink-strong)]'
                  "
                  @click="emit('update:themeMode', 'system')"
                >
                  <Monitor class="h-3.5 w-3.5" :class="themeMode === 'system' ? 'text-[var(--accent)]' : ''" />
                  <span class="truncate">{{ t('app.themeSystem') }}</span>
                </button>
              </div>
            </section>

            <!-- Light Theme Presets -->
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--ink-secondary)]">
                  <Sun class="h-3 w-3 text-[var(--accent)]" />
                  <span>{{ t('settings.lightTheme') }}</span>
                </span>
                <span class="text-[11px] text-[var(--ink-muted)]">{{ selectedLightName() }}</span>
              </div>

              <div class="grid grid-cols-3 gap-2">
                <button
                  v-for="preset in LIGHT_THEME_PRESETS"
                  :key="preset.id"
                  type="button"
                  class="flex flex-col gap-1.5 rounded-xl border p-2 text-left transition"
                  :class="
                    lightTheme === preset.id
                      ? 'border-[var(--accent)] bg-[var(--accent-soft)] ring-1 ring-[var(--accent)]'
                      : 'border-[var(--border)] bg-[var(--surface-subtle)] hover:border-[var(--border-strong)]'
                  "
                  @click="emit('update:lightTheme', preset.id)"
                >
                  <div
                    class="flex h-9 w-full overflow-hidden rounded-lg border border-black/10 p-1.5"
                    :style="{ backgroundColor: preset.preview.bg }"
                  >
                    <div class="mr-1.5 flex w-1/2 flex-col gap-1">
                      <div
                        class="h-1.5 w-7 rounded-full"
                        :style="{ backgroundColor: preset.preview.accent }"
                      />
                      <div
                        class="flex-1 rounded"
                        :style="{ backgroundColor: preset.preview.card }"
                      />
                    </div>
                    <div class="flex flex-1 flex-col gap-1">
                      <div
                        class="h-1.5 w-5 rounded-full"
                        :style="{ backgroundColor: preset.preview.secondary }"
                      />
                      <div
                        class="flex-1 rounded"
                        :style="{ backgroundColor: preset.preview.card }"
                      />
                    </div>
                  </div>
                  <div class="flex items-center justify-between gap-1">
                    <span class="truncate text-[11px] font-medium text-[var(--ink-strong)]">
                      {{ getThemePresetName(preset, locale) }}
                    </span>
                    <Check
                      v-if="lightTheme === preset.id"
                      class="h-3 w-3 shrink-0 text-[var(--accent)]"
                    />
                  </div>
                </button>
              </div>
            </section>

            <!-- Dark Theme Presets -->
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--ink-secondary)]">
                  <Moon class="h-3 w-3 text-[var(--accent)]" />
                  <span>{{ t('settings.darkTheme') }}</span>
                </span>
                <span class="text-[11px] text-[var(--ink-muted)]">{{ selectedDarkName() }}</span>
              </div>

              <div class="grid grid-cols-3 gap-2">
                <button
                  v-for="preset in DARK_THEME_PRESETS"
                  :key="preset.id"
                  type="button"
                  class="flex flex-col gap-1.5 rounded-xl border p-2 text-left transition"
                  :class="
                    darkTheme === preset.id
                      ? 'border-[var(--accent)] bg-[var(--accent-soft)] ring-1 ring-[var(--accent)]'
                      : 'border-[var(--border)] bg-[var(--surface-subtle)] hover:border-[var(--border-strong)]'
                  "
                  @click="emit('update:darkTheme', preset.id)"
                >
                  <div
                    class="flex h-9 w-full overflow-hidden rounded-lg border border-white/10 p-1.5"
                    :style="{ backgroundColor: preset.preview.bg }"
                  >
                    <div class="mr-1.5 flex w-1/2 flex-col gap-1">
                      <div
                        class="h-1.5 w-7 rounded-full"
                        :style="{ backgroundColor: preset.preview.accent }"
                      />
                      <div
                        class="flex-1 rounded"
                        :style="{ backgroundColor: preset.preview.card }"
                      />
                    </div>
                    <div class="flex flex-1 flex-col gap-1">
                      <div
                        class="h-1.5 w-5 rounded-full"
                        :style="{ backgroundColor: preset.preview.secondary }"
                      />
                      <div
                        class="flex-1 rounded"
                        :style="{ backgroundColor: preset.preview.card }"
                      />
                    </div>
                  </div>
                  <div class="flex items-center justify-between gap-1">
                    <span class="truncate text-[11px] font-medium text-[var(--ink-strong)]">
                      {{ getThemePresetName(preset, locale) }}
                    </span>
                    <Check
                      v-if="darkTheme === preset.id"
                      class="h-3 w-3 shrink-0 text-[var(--accent)]"
                    />
                  </div>
                </button>
              </div>
            </section>

            <!-- Typography: Font Family, Font Size Slider & Live Preview -->
            <section class="space-y-2.5">
              <div class="flex items-center justify-between">
                <span class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--ink-secondary)]">
                  <Type class="h-3 w-3 text-[var(--accent)]" />
                  <span>{{ t('settings.typography') }}</span>
                </span>
                <button
                  v-if="fontFamily !== DEFAULT_FONT_FAMILY || fontSize !== DEFAULT_FONT_SIZE"
                  type="button"
                  class="text-[11px] font-medium text-[var(--accent-ink)] transition hover:underline"
                  @click="resetTypography"
                >
                  {{ t('settings.fontSizeReset') }}
                </button>
              </div>

              <div class="space-y-3 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-3">
                <!-- System Font Searchable Selector -->
                <div class="space-y-1.5">
                  <div class="flex items-center justify-between text-[11px]">
                    <span class="font-medium text-[var(--ink-secondary)]">{{ t('settings.fontFamily') }}</span>
                    <span v-if="fontsLoaded" class="text-[var(--ink-muted)]">
                      {{ t('settings.fontCount', { count: systemFonts.length }) }}
                    </span>
                  </div>
                  <button
                    type="button"
                    class="flex w-full items-center justify-between gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-2 text-left text-xs transition hover:border-[var(--border-strong)]"
                    :class="fontDropdownOpen ? 'border-[var(--accent)] ring-1 ring-[var(--accent)]' : ''"
                    @click="toggleFontDropdown"
                  >
                    <span
                      class="truncate font-medium text-[var(--ink-strong)]"
                      :style="{ fontFamily: activeFontStack }"
                    >
                      {{ activeFontDisplayName }}
                    </span>
                    <ChevronUp v-if="fontDropdownOpen" class="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" />
                    <ChevronDown v-else class="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" />
                  </button>

                  <div
                    v-if="fontDropdownOpen"
                    class="overflow-hidden rounded-xl border border-[var(--border)] bg-[var(--surface)] shadow-[0_6px_20px_rgba(0,0,0,0.08)]"
                  >
                    <div class="flex items-center gap-2 border-b border-[var(--border)] px-2.5 py-2">
                      <Search class="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" />
                      <input
                        ref="fontSearchInputRef"
                        v-model="fontSearchQuery"
                        type="text"
                        class="w-full bg-transparent text-xs text-[var(--ink-strong)] placeholder:text-[var(--ink-muted)] focus:outline-none"
                        :placeholder="t('settings.fontSearchPlaceholder')"
                      />
                      <button
                        v-if="fontSearchQuery"
                        type="button"
                        class="rounded p-0.5 text-[var(--ink-muted)] transition hover:bg-[var(--surface-hover)] hover:text-[var(--ink)]"
                        @click="fontSearchQuery = ''"
                      >
                        <X class="h-3 w-3" />
                      </button>
                    </div>

                    <div class="max-h-[176px] overflow-y-auto p-1">
                      <!-- Pinned System Default -->
                      <button
                        v-if="!fontSearchQuery.trim()"
                        type="button"
                        class="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs transition"
                        :class="
                          fontFamily === DEFAULT_FONT_FAMILY
                            ? 'bg-[var(--accent-soft)] font-medium text-[var(--accent-ink)]'
                            : 'text-[var(--ink)] hover:bg-[var(--surface-hover)]'
                        "
                        @click="selectFontFamily(DEFAULT_FONT_FAMILY)"
                      >
                        <span class="truncate">{{ t('settings.fontSystemDefault') }}</span>
                        <Check
                          v-if="fontFamily === DEFAULT_FONT_FAMILY"
                          class="h-3.5 w-3.5 shrink-0 text-[var(--accent)]"
                        />
                      </button>

                      <div
                        v-if="loadingFonts"
                        class="px-2.5 py-4 text-center text-[11px] text-[var(--ink-muted)]"
                      >
                        {{ t('settings.fontLoading') }}
                      </div>

                      <div
                        v-else-if="filteredSystemFonts.length === 0"
                        class="px-2.5 py-4 text-center text-[11px] text-[var(--ink-muted)]"
                      >
                        {{ t('settings.fontNoMatch') }}
                      </div>

                      <button
                        v-for="sf in filteredSystemFonts"
                        v-else
                        :key="sf.family"
                        type="button"
                        class="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs transition"
                        :class="
                          fontFamily === sf.family
                            ? 'bg-[var(--accent-soft)] font-medium text-[var(--accent-ink)]'
                            : 'text-[var(--ink)] hover:bg-[var(--surface-hover)]'
                        "
                        @click="selectFontFamily(sf.family)"
                      >
                        <div class="flex min-w-0 items-baseline gap-1.5">
                          <span
                            class="truncate"
                            :style="{ fontFamily: buildFontStack(sf.family) }"
                          >
                            {{ sf.label }}
                          </span>
                          <span
                            v-if="sf.label !== sf.family"
                            class="truncate text-[10px] text-[var(--ink-muted)]"
                          >
                            {{ sf.family }}
                          </span>
                        </div>
                        <Check
                          v-if="fontFamily === sf.family"
                          class="h-3.5 w-3.5 shrink-0 text-[var(--accent)]"
                        />
                      </button>
                    </div>
                  </div>
                </div>

                <!-- Font Size Slider -->
                <div class="space-y-1.5">
                  <div class="flex items-center justify-between text-[11px]">
                    <span class="font-medium text-[var(--ink-secondary)]">{{ t('settings.fontSize') }}</span>
                    <span class="tabular-nums font-mono text-[var(--ink-muted)]">{{ fontSize }}px</span>
                  </div>
                  <div class="flex items-center gap-2.5">
                    <span class="text-[10px] font-medium text-[var(--ink-muted)]">A</span>
                    <input
                      type="range"
                      :min="MIN_FONT_SIZE"
                      :max="MAX_FONT_SIZE"
                      step="1"
                      :value="fontSize"
                      class="h-1.5 flex-1 cursor-pointer accent-[var(--accent)]"
                      @input="handleFontSizeInput"
                    />
                    <span class="text-sm font-semibold text-[var(--ink-secondary)]">A</span>
                  </div>
                </div>

                <!-- Live Typography Preview Card -->
                <div
                  class="rounded-xl border border-[var(--border)] bg-[var(--surface)] p-3 shadow-[0_1px_2px_rgba(0,0,0,0.03)]"
                  :style="{ fontFamily: activeFontStack }"
                >
                  <div class="flex items-center justify-between gap-2">
                    <div class="flex min-w-0 items-center gap-1.5">
                      <Video class="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
                      <span
                        class="truncate font-semibold text-[var(--ink-strong)]"
                        :style="{
                          fontFamily: activeEditorialStack,
                          fontSize: `${Math.round(fontSize * 0.875)}px`,
                        }"
                      >
                        {{ t('settings.fontPreviewTitle') }}
                      </span>
                      <span class="shrink-0 rounded-md bg-[var(--accent-soft)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-ink)]">
                        Q1
                      </span>
                    </div>
                    <span
                      class="tabular-nums shrink-0 text-[var(--ink-muted)]"
                      :style="{ fontSize: `${Math.round(fontSize * 0.6875)}px` }"
                    >
                      {{ t('settings.fontPreviewTime') }}
                    </span>
                  </div>
                  <p
                    class="mt-1.5 leading-relaxed text-[var(--ink-secondary)]"
                    :style="{ fontSize: `${Math.round(fontSize * 0.75)}px` }"
                  >
                    {{ t('settings.fontPreviewNote') }}
                  </p>
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 3: Reminders -->
          <div v-else-if="activeTab === 'reminders' && settings" class="space-y-4">
            <section class="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
              <div class="flex items-center justify-between gap-4 px-3.5 py-3.5">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.defaultMeetingRemind') }}</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    {{ t('settings.defaultMeetingRemindSub') }}
                  </div>
                </div>
                <select
                  v-model="settings.reminders.default_meeting_minutes"
                  class="w-36 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  @change="persistSettings(t('toast.meetingRemindUpdated'))"
                >
                  <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                    {{ opt.label }}
                  </option>
                </select>
              </div>

              <div class="flex items-center justify-between gap-4 px-3.5 py-3.5">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.defaultTaskRemind') }}</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    {{ t('settings.defaultTaskRemindSub') }}
                  </div>
                </div>
                <select
                  v-model="settings.reminders.default_task_minutes"
                  class="w-36 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  @change="persistSettings(t('toast.taskRemindUpdated'))"
                >
                  <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                    {{ opt.label }}
                  </option>
                </select>
              </div>

              <div class="flex items-center justify-between gap-4 px-3.5 py-3.5">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.testNotification') }}</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    {{ t('settings.testNotificationSub') }}
                  </div>
                </div>
                <button
                  type="button"
                  :disabled="testingNotification"
                  class="shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1.5 font-medium text-[var(--ink-strong)] transition hover:bg-[var(--recessed)] disabled:opacity-50"
                  @click="handleTestNotification"
                >
                  {{ t('settings.testNotificationBtn') }}
                </button>
              </div>
            </section>

            <!-- Sync Priority & Reminder Rules -->
            <section class="space-y-2.5">
              <div class="flex items-center justify-between gap-2">
                <span class="flex items-center gap-1 text-[11px] font-semibold text-[var(--ink-secondary)]">
                  <span>{{ t('settings.syncRulesTitle') }}</span>
                  <InfoTooltip :text="t('settings.syncRulesTip')" />
                </span>
                <div class="flex items-center gap-1.5">
                  <button
                    v-if="(settings.sync_rules?.length ?? 0) > 0"
                    type="button"
                    :disabled="applyingSyncRules"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-50"
                    @click="handleApplySyncRulesToExisting"
                  >
                    {{ t('settings.syncRulesApplyExisting') }}
                  </button>
                  <button
                    type="button"
                    class="flex items-center gap-1 rounded-xl bg-[var(--accent)] px-2.5 py-1 text-[11px] font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
                    @click="showRuleForm ? (showRuleForm = false) : openAddRuleForm()"
                  >
                    <Plus class="h-3 w-3" />
                    <span>{{ t('settings.syncRulesAdd') }}</span>
                  </button>
                </div>
              </div>

              <!-- Add / Edit Rule Form -->
              <form
                v-if="showRuleForm"
                class="space-y-2 rounded-xl border border-[var(--accent-border)] bg-[var(--surface-subtle)] p-3"
                @submit.prevent="saveSyncRuleForm"
              >
                <div class="grid grid-cols-2 gap-2">
                  <input
                    v-model="ruleName"
                    type="text"
                    :placeholder="t('settings.syncRulesNamePlaceholder')"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  />
                  <select
                    v-model="ruleSourceId"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  >
                    <option value="">{{ t('settings.syncRulesAllSources') }}</option>
                    <option v-for="s in sources" :key="s.id" :value="s.id">
                      {{ s.name }}
                    </option>
                  </select>
                </div>

                <div class="grid grid-cols-3 gap-2">
                  <select
                    v-model="ruleKindFilter"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  >
                    <option value="all">{{ t('settings.syncRulesKindAll') }}</option>
                    <option value="meeting">{{ t('settings.syncRulesKindMeeting') }}</option>
                    <option value="task">{{ t('settings.syncRulesKindTask') }}</option>
                  </select>
                  <select
                    v-model="ruleMatchField"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  >
                    <option value="title">{{ t('settings.syncRulesFieldTitle') }}</option>
                    <option value="notes">{{ t('settings.syncRulesFieldNotes') }}</option>
                    <option value="link">{{ t('settings.syncRulesFieldLink') }}</option>
                    <option value="any">{{ t('settings.syncRulesFieldAny') }}</option>
                  </select>
                  <select
                    v-model="ruleMatchMode"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  >
                    <option value="contains">{{ t('settings.syncRulesModeContains') }}</option>
                    <option value="regex">{{ t('settings.syncRulesModeRegex') }}</option>
                  </select>
                </div>

                <input
                  v-model="rulePattern"
                  type="text"
                  required
                  :placeholder="
                    ruleMatchMode === 'regex'
                      ? t('settings.syncRulesPatternRegexPlaceholder')
                      : t('settings.syncRulesPatternContainsPlaceholder')
                  "
                  class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  :class="ruleMatchMode === 'regex' ? 'font-mono' : ''"
                />

                <div class="grid grid-cols-2 gap-2">
                  <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                    <span>{{ t('settings.syncRulesPriorityLabel') }}</span>
                    <select
                      v-model="ruleQuadrant"
                      class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                    >
                      <option value="">{{ t('settings.syncRulesPriorityKeep') }}</option>
                      <option value="Q1">{{ t('settings.syncRulesPriorityQ1') }}</option>
                      <option value="Q2">{{ t('settings.syncRulesPriorityQ2') }}</option>
                      <option value="Q3">{{ t('settings.syncRulesPriorityQ3') }}</option>
                      <option value="Q4">{{ t('settings.syncRulesPriorityQ4') }}</option>
                    </select>
                  </label>
                  <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                    <span>{{ t('settings.syncRulesRemindLabel') }}</span>
                    <select
                      v-model="ruleRemindValue"
                      class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                    >
                      <option value="default">{{ t('settings.syncRulesRemindKeep') }}</option>
                      <option value="none">{{ t('editor.remindNone') }}</option>
                      <option value="0">{{ t('editor.remind0') }}</option>
                      <option value="5">{{ t('editor.remind5') }}</option>
                      <option value="10">{{ t('editor.remind10') }}</option>
                      <option value="15">{{ t('editor.remind15') }}</option>
                      <option value="30">{{ t('editor.remind30') }}</option>
                      <option value="60">{{ t('editor.remind60') }}</option>
                    </select>
                  </label>
                </div>

                <div class="flex justify-end gap-2 pt-0.5">
                  <button
                    type="button"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                    @click="showRuleForm = false; resetRuleForm()"
                  >
                    {{ t('editor.cancel') }}
                  </button>
                  <button
                    type="submit"
                    class="rounded-xl bg-[var(--accent)] px-3 py-1 text-[11px] font-medium text-white hover:bg-[var(--accent-hover)]"
                  >
                    {{ t('settings.syncRulesSave') }}
                  </button>
                </div>
              </form>

              <!-- Rules List -->
              <ul v-if="(settings.sync_rules?.length ?? 0) > 0" class="space-y-1.5">
                <li
                  v-for="(rule, idx) in settings.sync_rules"
                  :key="rule.id"
                  class="flex items-center justify-between gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-3 py-2"
                  :class="rule.enabled ? '' : 'opacity-60'"
                >
                  <div class="min-w-0 flex-1 space-y-0.5">
                    <div class="flex items-center gap-1.5">
                      <span class="truncate font-medium text-[var(--ink-strong)]">
                        {{ rule.name || rule.pattern }}
                      </span>
                      <span class="shrink-0 rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] text-[var(--ink-secondary)]">
                        {{ formatSyncRuleSourceName(rule.source_id) }}
                      </span>
                      <span
                        v-if="rule.quadrant"
                        class="shrink-0 rounded-md bg-[var(--accent-soft)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--accent-ink)]"
                      >
                        {{ rule.quadrant }}
                      </span>
                      <span
                        v-if="formatSyncRuleRemind(rule.remind_action)"
                        class="shrink-0 rounded-md bg-[var(--sage-soft)] px-1.5 py-0.5 text-[10px] text-[var(--sage-ink)]"
                      >
                        {{ formatSyncRuleRemind(rule.remind_action) }}
                      </span>
                    </div>
                    <div class="truncate text-[10px] text-[var(--ink-muted)]">
                      {{ formatSyncRuleField(rule.match_field) }}
                      · {{ rule.match_mode === 'regex' ? t('settings.syncRulesModeRegex') : t('settings.syncRulesModeContains') }}:
                      <span :class="rule.match_mode === 'regex' ? 'font-mono' : ''">{{ rule.pattern }}</span>
                    </div>
                  </div>

                  <div class="flex shrink-0 items-center gap-0.5">
                    <button
                      type="button"
                      :disabled="idx === 0"
                      class="rounded-md p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-30"
                      :title="t('settings.syncRulesMoveUp')"
                      @click="moveSyncRule(idx, -1)"
                    >
                      <ChevronUp class="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      :disabled="idx === settings.sync_rules.length - 1"
                      class="rounded-md p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-30"
                      :title="t('settings.syncRulesMoveDown')"
                      @click="moveSyncRule(idx, 1)"
                    >
                      <ChevronDown class="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      class="rounded-md p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
                      :title="t('settings.pluginEditConfig')"
                      @click="openEditRuleForm(rule)"
                    >
                      <Pencil class="h-3 w-3" />
                    </button>
                    <ToggleSwitch
                      :model-value="rule.enabled"
                      size="sm"
                      class="mx-1"
                      :aria-label="rule.name || rule.pattern"
                      @update:model-value="toggleSyncRuleEnabled(rule.id)"
                    />
                    <button
                      type="button"
                      class="rounded-md p-1 text-[var(--ink-faint)] transition hover:bg-[#C5503B]/10 hover:text-[#C5503B]"
                      :title="t('settings.deleteSource')"
                      @click="deleteSyncRule(rule.id)"
                    >
                      <Trash2 class="h-3.5 w-3.5" />
                    </button>
                  </div>
                </li>
              </ul>

              <div
                v-else-if="!showRuleForm"
                class="rounded-xl border border-dashed border-[var(--border-strong)] px-4 py-5 text-center text-[11px] text-[var(--ink-muted)]"
              >
                {{ t('settings.syncRulesEmpty') }}
              </div>
            </section>
          </div>

          <!-- Tab 3: External Sources -->
          <div v-else-if="activeTab === 'sources'" class="space-y-3.5">
            <!-- Built-in Open-Source & Apple iCloud Holiday ICS Presets -->
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="flex items-center gap-1 text-[11px] font-semibold text-[var(--ink-secondary)]">
                  <span>{{ t('settings.builtinCalendars') }}</span>
                  <InfoTooltip :text="t('settings.builtinCalendarsTip')" />
                </span>
                <button
                  type="button"
                  class="flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-medium text-[var(--accent-ink)] transition hover:bg-[var(--accent-soft)]"
                  @click="showAllIcsPresets = !showAllIcsPresets"
                >
                  <span>{{ showAllIcsPresets ? t('settings.collapseList') : t('settings.allRegions', { count: BUILTIN_ICS_PRESETS.length }) }}</span>
                  <ChevronUp v-if="showAllIcsPresets" class="h-3 w-3" />
                  <ChevronDown v-else class="h-3 w-3" />
                </button>
              </div>

              <!-- Featured Quick Pills (collapsed default) -->
              <div v-if="!showAllIcsPresets" class="grid grid-cols-3 gap-1.5">
                <button
                  v-for="preset in FEATURED_ICS_PRESETS"
                  :key="preset.id"
                  type="button"
                  :disabled="isPresetSubscribed(preset) || addingPresetId === preset.id"
                  :title="getIcsPresetDesc(preset, locale)"
                  class="flex items-center justify-between gap-1.5 rounded-xl border px-2.5 py-2 text-left transition"
                  :class="
                    isPresetSubscribed(preset)
                      ? 'border-[var(--sage-border)] bg-[var(--sage-soft)] text-[var(--sage-ink)]'
                      : 'border-[var(--border)] bg-[var(--surface-subtle)] text-[var(--ink)] hover:border-[var(--accent-border)] hover:bg-[var(--surface)]'
                  "
                  @click="handleSubscribePreset(preset)"
                >
                  <div class="min-w-0">
                    <div class="flex items-center gap-1">
                      <span class="shrink-0 rounded bg-[var(--recessed)] px-1 py-0.5 font-mono text-[9px] font-semibold text-[var(--ink-secondary)]">
                        {{ preset.tag }}
                      </span>
                      <span class="truncate text-[11px] font-medium">{{ getIcsPresetName(preset, locale) }}</span>
                    </div>
                  </div>
                  <Check v-if="isPresetSubscribed(preset)" class="h-3.5 w-3.5 shrink-0 text-[var(--sage)]" />
                  <RefreshCw
                    v-else-if="addingPresetId === preset.id"
                    class="h-3.5 w-3.5 shrink-0 animate-spin text-[var(--accent)]"
                  />
                  <Plus v-else class="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" />
                </button>
              </div>

              <!-- Full Searchable Apple iCloud & Open-Source Holiday Directory -->
              <div
                v-else
                class="space-y-2 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-2.5"
              >
                <div class="relative">
                  <Search class="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--ink-muted)]" />
                  <input
                    v-model="icsPresetSearch"
                    type="text"
                    :placeholder="t('settings.searchRegion')"
                    class="w-full rounded-lg border border-[var(--border)] bg-[var(--surface)] py-1.5 pr-2.5 pl-8 text-[11px] text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                  />
                </div>

                <div class="grid max-h-44 grid-cols-2 gap-1.5 overflow-y-auto pr-0.5">
                  <button
                    v-for="preset in filteredIcsPresets"
                    :key="preset.id"
                    type="button"
                    :disabled="isPresetSubscribed(preset) || addingPresetId === preset.id"
                    :title="getIcsPresetDesc(preset, locale)"
                    class="flex items-center justify-between gap-1.5 rounded-lg border px-2 py-1.5 text-left transition"
                    :class="
                      isPresetSubscribed(preset)
                        ? 'border-[var(--sage-border)] bg-[var(--sage-soft)] text-[var(--sage-ink)]'
                        : 'border-[var(--border)] bg-[var(--surface)] text-[var(--ink)] hover:border-[var(--accent-border)]'
                    "
                    @click="handleSubscribePreset(preset)"
                  >
                    <div class="flex min-w-0 items-center gap-1.5">
                      <span class="shrink-0 rounded bg-[var(--recessed)] px-1 py-0.5 font-mono text-[9px] font-semibold text-[var(--ink-secondary)]">
                        {{ preset.tag }}
                      </span>
                      <span class="truncate text-[11px] font-medium">{{ getIcsPresetName(preset, locale) }}</span>
                    </div>
                    <Check v-if="isPresetSubscribed(preset)" class="h-3.5 w-3.5 shrink-0 text-[var(--sage)]" />
                    <RefreshCw
                      v-else-if="addingPresetId === preset.id"
                      class="h-3.5 w-3.5 shrink-0 animate-spin text-[var(--accent)]"
                    />
                    <Plus v-else class="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" />
                  </button>
                </div>

                <p
                  v-if="filteredIcsPresets.length === 0"
                  class="py-3 text-center text-[11px] text-[var(--ink-muted)]"
                >
                  {{ t('settings.noMatchingCalendar') }}
                </p>
              </div>
            </section>

            <div class="flex items-center justify-between">
              <span class="flex items-center gap-1 text-[11px] text-[var(--ink-muted)]">
                <span>{{ t('settings.configuredSources', { count: sources.length }) }}</span>
                <InfoTooltip :text="t('settings.oneWayTip')" />
              </span>
              <div class="flex items-center gap-1.5">
                <input
                  ref="importInputRef"
                  type="file"
                  accept=".ics,.hol,.json"
                  class="hidden"
                  @change="handleLocalFileSelected"
                />
                <button
                  type="button"
                  :disabled="importingFile"
                  class="flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-50"
                  :title="t('settings.importFileTitle')"
                  @click="triggerLocalImportPicker"
                >
                  <Upload class="h-3.5 w-3.5" />
                  <span>{{ t('settings.importFile') }}</span>
                </button>
                <button
                  type="button"
                  class="flex items-center gap-1 rounded-xl bg-[var(--accent)] px-3 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
                  @click="showAddForm = !showAddForm"
                >
                  <Plus class="h-3.5 w-3.5" />
                  <span>{{ t('settings.customSource') }}</span>
                </button>
              </div>
            </div>

            <form
              v-if="showAddForm"
              class="space-y-2.5 rounded-xl border border-[var(--accent-border)] bg-[var(--surface-subtle)] p-3"
              @submit.prevent="handleAddSource"
            >
              <div class="grid grid-cols-2 gap-2">
                <input
                  v-model="newName"
                  type="text"
                  required
                  :placeholder="t('settings.sourceNamePlaceholder')"
                  class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                />
                <select
                  :value="newSourceSelectValue"
                  class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  @change="handleSourceTypeSelectChange(($event.target as HTMLSelectElement).value)"
                >
                  <option value="ics">{{ t('settings.typeIcs') }}</option>
                  <option value="http_pull">{{ t('settings.typeHttpPull') }}</option>
                  <option v-if="platformCaps.os === 'windows'" value="outlook_local">
                    {{ t('settings.typeOutlookLocal') }}
                  </option>
                  <optgroup v-if="pluginData.plugins.length > 0" :label="t('settings.pluginOptionGroup')">
                    <option
                      v-for="p in pluginData.plugins"
                      :key="p.manifest.id"
                      :value="`plugin:${p.manifest.id}`"
                    >
                      {{ locale === 'en-US' && p.manifest.nameEn ? p.manifest.nameEn : p.manifest.name }}
                    </option>
                  </optgroup>
                </select>
              </div>

              <div class="space-y-2">
                <PluginConfigForm
                  v-if="newType === 'plugin' && selectedPluginManifest"
                  :manifest="selectedPluginManifest"
                  :locale="locale"
                  :model-value="newPluginConfig"
                  :window-past-days="newPluginPastDays"
                  :window-future-days="newPluginFutureDays"
                  :allow-insecure-tls="newPluginAllowInsecureTls"
                  @update:model-value="newPluginConfig = $event"
                  @update:window-past-days="newPluginPastDays = $event"
                  @update:window-future-days="newPluginFutureDays = $event"
                  @update:allow-insecure-tls="newPluginAllowInsecureTls = $event"
                />
                <div v-else-if="newType !== 'outlook_local'" class="space-y-2">
                  <input
                    v-model="newUrl"
                    type="url"
                    required
                    :placeholder="
                      newType === 'ics'
                        ? t('settings.sourceUrlIcsPlaceholder')
                        : t('settings.sourceUrlPullPlaceholder')
                    "
                    class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  />
                  <div v-if="newType === 'ics'" class="grid grid-cols-2 gap-2">
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span class="flex items-center gap-1">
                        <span>{{ t('settings.pluginWindowPast') }}</span>
                        <InfoTooltip :text="t('settings.syncWindowTip')" />
                      </span>
                      <input
                        v-model.number="newWindowPastDays"
                        type="number"
                        min="0"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span>{{ t('settings.pluginWindowFuture') }}</span>
                      <input
                        v-model.number="newWindowFutureDays"
                        type="number"
                        min="1"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                  </div>
                </div>
                <div v-else class="space-y-2">
                  <div
                    class="rounded-xl border px-2.5 py-2 text-[11px] leading-relaxed"
                    :class="
                      platformCaps.outlook_local_available
                        ? 'border-[var(--border)] bg-[var(--surface)] text-[var(--ink-secondary)]'
                        : 'border-[#C5503B]/30 bg-[#C5503B]/10 text-[#C5503B]'
                    "
                  >
                    {{
                      platformCaps.outlook_local_available
                        ? t('settings.outlookLocalHint')
                        : t('settings.outlookLocalUnavailable')
                    }}
                  </div>
                  <div class="grid grid-cols-2 gap-2">
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span class="flex items-center gap-1">
                        <span>{{ t('settings.pluginWindowPast') }}</span>
                        <InfoTooltip :text="t('settings.syncWindowTip')" />
                      </span>
                      <input
                        v-model.number="newWindowPastDays"
                        type="number"
                        min="0"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span>{{ t('settings.pluginWindowFuture') }}</span>
                      <input
                        v-model.number="newWindowFutureDays"
                        type="number"
                        min="1"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                  </div>
                  <div class="space-y-1.5">
                    <div class="flex items-center justify-between gap-2">
                      <div class="flex items-center gap-1 text-[11px] text-[var(--ink-secondary)]">
                        <span>{{ t('settings.outlookBodyLinkRegex') }}</span>
                        <InfoTooltip :text="t('settings.outlookBodyLinkRegexTip')" />
                      </div>
                      <button
                        type="button"
                        class="inline-flex items-center gap-1 rounded-lg px-2 py-0.5 text-[11px] font-medium text-[var(--accent-ink)] transition hover:bg-[var(--accent-soft)]"
                        @click="newOutlookBodyLinkRules.push({ label: '', pattern: '' })"
                      >
                        <Plus class="h-3 w-3" />
                        <span>{{ t('settings.outlookAddRule') }}</span>
                      </button>
                    </div>
                    <div
                      v-for="(rule, rIdx) in newOutlookBodyLinkRules"
                      :key="rIdx"
                      class="flex items-center gap-1.5"
                    >
                      <button
                        type="button"
                        role="radio"
                        :aria-checked="Boolean(rule.is_primary)"
                        :title="t('settings.outlookRulePrimaryTip')"
                        class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition"
                        :class="
                          rule.is_primary
                            ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                            : 'border-[var(--border-strong)] bg-[var(--surface)] hover:border-[var(--accent)]'
                        "
                        @click="
                          newOutlookBodyLinkRules.forEach((r, i) => {
                            r.is_primary = i === rIdx ? !r.is_primary : false;
                          })
                        "
                      >
                        <span
                          v-if="rule.is_primary"
                          class="h-2 w-2 rounded-full bg-[var(--accent)]"
                        />
                      </button>
                      <input
                        v-model="rule.label"
                        type="text"
                        :placeholder="t('settings.outlookRuleLabelPlaceholder')"
                        class="w-28 shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                      <input
                        v-model="rule.pattern"
                        type="text"
                        :placeholder="t('settings.outlookBodyLinkRegexPlaceholder')"
                        class="min-w-0 flex-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                      <button
                        type="button"
                        class="shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--ink-muted)] transition hover:border-[#C5503B]/40 hover:text-[#C5503B]"
                        :title="t('editor.delete')"
                        @click="newOutlookBodyLinkRules.splice(rIdx, 1)"
                      >
                        <Trash2 class="h-3 w-3" />
                      </button>
                    </div>
                  </div>
                </div>
                <div class="flex items-center justify-between gap-2">
                  <label
                    class="flex cursor-pointer items-center gap-1.5 text-[11px] text-[var(--ink-secondary)] select-none"
                    :title="t('settings.autoSyncTitle')"
                    @click="newAutoSync = !newAutoSync"
                  >
                    <ToggleSwitch
                      :model-value="newAutoSync"
                      size="sm"
                      :aria-label="t('settings.switchSync')"
                      @click.stop
                      @update:model-value="newAutoSync = $event"
                    />
                    <span>{{ t('settings.switchSync') }}</span>
                  </label>

                  <div v-if="newAutoSync" class="flex items-center gap-1.5 text-[11px] text-[var(--ink-muted)]">
                    <input
                      v-model.number="newPollMinutes"
                      type="number"
                      min="1"
                      max="1440"
                      class="w-16 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2 py-1 text-center text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      :title="t('settings.pollMinutesTitle')"
                    />
                    <span>{{ t('settings.pollUnit') }}</span>
                  </div>
                </div>
              </div>

              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1.5 font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)]"
                  @click="showAddForm = false"
                >
                  {{ t('editor.cancel') }}
                </button>
                <button
                  type="submit"
                  class="rounded-xl bg-[var(--accent)] px-3.5 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
                >
                  {{ t('editor.create') }}
                </button>
              </div>
            </form>

            <ul class="space-y-2">
              <li
                v-for="src in sources"
                :key="src.id"
                class="group rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-3"
              >
                <!-- Row 1: Title + Type Badge + Compact Icon Actions -->
                <div class="flex items-center justify-between gap-2">
                  <div class="flex min-w-0 flex-1 items-center gap-1.5">
                    <input
                      v-if="editingSourceId === src.id"
                      ref="renameInputRef"
                      v-model="editingSourceName"
                      type="text"
                      class="min-w-0 flex-1 rounded-lg border border-[var(--accent)] bg-[var(--surface)] px-2 py-0.5 text-xs font-semibold text-[var(--ink-strong)] outline-none"
                      @keydown.enter.prevent="commitRenameSource(src)"
                      @keydown.escape.prevent="cancelRenameSource"
                      @blur="commitRenameSource(src)"
                    />
                    <template v-else>
                      <button
                        type="button"
                        class="min-w-0 truncate text-left font-semibold text-[var(--ink-strong)] transition hover:text-[var(--accent-ink)]"
                        :title="src.name"
                        @click="startRenameSource(src)"
                      >
                        {{ src.name }}
                      </button>
                      <button
                        type="button"
                        class="shrink-0 rounded-md p-0.5 text-[var(--ink-faint)] opacity-0 transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] group-hover:opacity-100"
                        :title="t('settings.renameSource')"
                        @click="startRenameSource(src)"
                      >
                        <Pencil class="h-3 w-3" />
                      </button>
                    </template>
                    <span
                      class="max-w-[130px] shrink-0 truncate rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--ink-secondary)]"
                      :title="sourceTypeLabel(src)"
                    >
                      {{ sourceTypeLabel(src) }}
                    </span>
                  </div>

                  <div class="flex shrink-0 items-center gap-0.5">
                    <button
                      v-if="src.source_type === 'plugin' && !isPluginMissing(src)"
                      type="button"
                      class="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
                      :title="t('settings.pluginEditConfig')"
                      @click="toggleConfigurePluginSource(src)"
                    >
                      <Settings2 class="h-3.5 w-3.5" />
                    </button>
                    <button
                      v-if="src.source_type === 'outlook_local'"
                      type="button"
                      class="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
                      :title="t('settings.pluginEditConfig')"
                      @click="toggleConfigureOutlookSource(src)"
                    >
                      <Settings2 class="h-3.5 w-3.5" />
                    </button>
                    <button
                      v-if="src.source_type === 'ics' && !isLocalImportSource(src)"
                      type="button"
                      class="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
                      :title="t('settings.pluginEditConfig')"
                      @click="toggleConfigureIcsSource(src)"
                    >
                      <Settings2 class="h-3.5 w-3.5" />
                    </button>
                    <button
                      v-if="src.source_type === 'plugin'"
                      type="button"
                      class="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
                      :title="t('settings.pluginViewLogs')"
                      @click="togglePluginLogs(src)"
                    >
                      <FileText class="h-3.5 w-3.5" />
                    </button>
                    <button
                      v-if="src.source_type !== 'local_push' && !isLocalImportSource(src)"
                      type="button"
                      :disabled="syncingId === src.id || isPluginMissing(src)"
                      class="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-50"
                      :title="t('settings.syncNow')"
                      @click="handleSyncNow(src.id)"
                    >
                      <RefreshCw class="h-3.5 w-3.5" :class="syncingId === src.id ? 'animate-spin' : ''" />
                    </button>
                    <button
                      type="button"
                      class="rounded-lg p-1.5 text-[var(--ink-faint)] transition hover:bg-[#C5503B]/10 hover:text-[#C5503B]"
                      :title="t('settings.deleteSource')"
                      @click="handleDeleteSource(src.id)"
                    >
                      <Trash2 class="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                <!-- Row 2: Sync Status / ID + Adaptive Toggles -->
                <div class="mt-2 flex flex-wrap items-center justify-between gap-x-3 gap-y-1.5">
                  <div class="min-w-0 flex-1">
                    <div
                      v-if="src.source_type === 'local_push'"
                      class="truncate font-mono text-[10px] text-[var(--ink-muted)]"
                    >
                      ID: {{ src.id }}
                    </div>
                    <p v-if="isPluginMissing(src)" class="text-[11px] font-medium text-[#C5503B]">
                      {{ t('settings.pluginMissing') }}
                    </p>
                    <p v-else-if="src.last_sync_error" class="break-words text-[11px] text-[#C5503B]">
                      {{ t('settings.syncError', { msg: src.last_sync_error }) }}
                    </p>
                    <p v-else-if="src.last_sync_at" class="tabular-nums text-[11px] text-[var(--ink-muted)]">
                      {{ t('settings.lastSync', { time: new Date(src.last_sync_at * 1000).toLocaleString(locale) }) }}
                    </p>
                  </div>

                  <div class="flex shrink-0 items-center gap-3">
                    <label
                      class="flex cursor-pointer items-center gap-1.5 text-[10px] text-[var(--ink-secondary)] select-none"
                      :title="t('settings.showInTodosTitle')"
                      @click="handleToggleShowInTodos(src)"
                    >
                      <span>{{ t('settings.switchTodos') }}</span>
                      <ToggleSwitch
                        :model-value="sourceShowsInTodos(src)"
                        size="sm"
                        :aria-label="t('settings.showInTodos')"
                        @click.stop
                        @update:model-value="handleToggleShowInTodos(src)"
                      />
                    </label>
                    <label
                      v-if="!isLocalImportSource(src)"
                      class="flex cursor-pointer items-center gap-1.5 text-[10px] text-[var(--ink-secondary)] select-none"
                      :title="t('settings.autoSyncTitle')"
                      @click="handleToggleEnabled(src)"
                    >
                      <span>{{ t('settings.switchSync') }}</span>
                      <ToggleSwitch
                        :model-value="src.enabled"
                        size="sm"
                        :aria-label="t('settings.switchSync')"
                        @click.stop
                        @update:model-value="handleToggleEnabled(src)"
                      />
                    </label>
                  </div>
                </div>

                <!-- Inline Outlook Local Config Editor -->
                <div
                  v-if="configuringSourceId === src.id && src.source_type === 'outlook_local'"
                  class="mt-3 space-y-2.5 border-t border-[var(--border)] pt-3"
                >
                  <div class="grid grid-cols-3 gap-2">
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span class="flex items-center gap-1">
                        <span>{{ t('settings.pluginWindowPast') }}</span>
                        <InfoTooltip :text="t('settings.syncWindowTip')" />
                      </span>
                      <input
                        v-model.number="editOutlookPastDays"
                        type="number"
                        min="0"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span>{{ t('settings.pluginWindowFuture') }}</span>
                      <input
                        v-model.number="editOutlookFutureDays"
                        type="number"
                        min="1"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span>{{ t('settings.pollIntervalLabel') }}</span>
                      <input
                        v-model.number="editOutlookPollMinutes"
                        type="number"
                        min="1"
                        max="1440"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                  </div>
                  <div class="space-y-1.5">
                    <div class="flex items-center justify-between gap-2">
                      <div class="flex items-center gap-1 text-[11px] text-[var(--ink-secondary)]">
                        <span>{{ t('settings.outlookBodyLinkRegex') }}</span>
                        <InfoTooltip :text="t('settings.outlookBodyLinkRegexTip')" />
                      </div>
                      <button
                        type="button"
                        class="inline-flex items-center gap-1 rounded-lg px-2 py-0.5 text-[11px] font-medium text-[var(--accent-ink)] transition hover:bg-[var(--accent-soft)]"
                        @click="editOutlookBodyLinkRules.push({ label: '', pattern: '' })"
                      >
                        <Plus class="h-3 w-3" />
                        <span>{{ t('settings.outlookAddRule') }}</span>
                      </button>
                    </div>
                    <div
                      v-for="(rule, rIdx) in editOutlookBodyLinkRules"
                      :key="rIdx"
                      class="flex items-center gap-1.5"
                    >
                      <button
                        type="button"
                        role="radio"
                        :aria-checked="Boolean(rule.is_primary)"
                        :title="t('settings.outlookRulePrimaryTip')"
                        class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition"
                        :class="
                          rule.is_primary
                            ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                            : 'border-[var(--border-strong)] bg-[var(--surface)] hover:border-[var(--accent)]'
                        "
                        @click="
                          editOutlookBodyLinkRules.forEach((r, i) => {
                            r.is_primary = i === rIdx ? !r.is_primary : false;
                          })
                        "
                      >
                        <span
                          v-if="rule.is_primary"
                          class="h-2 w-2 rounded-full bg-[var(--accent)]"
                        />
                      </button>
                      <input
                        v-model="rule.label"
                        type="text"
                        :placeholder="t('settings.outlookRuleLabelPlaceholder')"
                        class="w-28 shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                      <input
                        v-model="rule.pattern"
                        type="text"
                        :placeholder="t('settings.outlookBodyLinkRegexPlaceholder')"
                        class="min-w-0 flex-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                      <button
                        type="button"
                        class="shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--ink-muted)] transition hover:border-[#C5503B]/40 hover:text-[#C5503B]"
                        :title="t('editor.delete')"
                        @click="editOutlookBodyLinkRules.splice(rIdx, 1)"
                      >
                        <Trash2 class="h-3 w-3" />
                      </button>
                    </div>
                  </div>
                  <div class="flex justify-end gap-2">
                    <button
                      type="button"
                      class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                      @click="configuringSourceId = null"
                    >
                      {{ t('editor.cancel') }}
                    </button>
                    <button
                      type="button"
                      :disabled="savingOutlookConfig"
                      class="rounded-xl bg-[var(--accent)] px-3 py-1 text-[11px] font-medium text-white hover:bg-[var(--accent-hover)] disabled:opacity-50"
                      @click="saveOutlookSourceConfig(src)"
                    >
                      {{ t('settings.pluginSaveConfig') }}
                    </button>
                  </div>
                </div>

                <!-- Inline ICS Feed Config Editor -->
                <div
                  v-if="configuringSourceId === src.id && src.source_type === 'ics' && !isLocalImportSource(src)"
                  class="mt-3 space-y-2.5 border-t border-[var(--border)] pt-3"
                >
                  <div class="space-y-1">
                    <div class="text-[11px] text-[var(--ink-secondary)]">
                      {{ t('settings.icsUrlLabel') }}
                    </div>
                    <input
                      v-model="editIcsUrl"
                      type="url"
                      :placeholder="t('settings.sourceUrlIcsPlaceholder')"
                      class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                    />
                  </div>
                  <div class="grid grid-cols-3 gap-2">
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span class="flex items-center gap-1">
                        <span>{{ t('settings.pluginWindowPast') }}</span>
                        <InfoTooltip :text="t('settings.syncWindowTip')" />
                      </span>
                      <input
                        v-model.number="editIcsPastDays"
                        type="number"
                        min="0"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span>{{ t('settings.pluginWindowFuture') }}</span>
                      <input
                        v-model.number="editIcsFutureDays"
                        type="number"
                        min="1"
                        max="3650"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                    <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
                      <span>{{ t('settings.pollIntervalLabel') }}</span>
                      <input
                        v-model.number="editIcsPollMinutes"
                        type="number"
                        min="1"
                        max="1440"
                        class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                      />
                    </label>
                  </div>
                  <div class="flex justify-end gap-2">
                    <button
                      type="button"
                      class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                      @click="configuringSourceId = null"
                    >
                      {{ t('editor.cancel') }}
                    </button>
                    <button
                      type="button"
                      :disabled="savingIcsConfig"
                      class="rounded-xl bg-[var(--accent)] px-3 py-1 text-[11px] font-medium text-white hover:bg-[var(--accent-hover)] disabled:opacity-50"
                      @click="saveIcsSourceConfig(src)"
                    >
                      {{ t('settings.pluginSaveConfig') }}
                    </button>
                  </div>
                </div>

                <!-- Inline Plugin Config Editor -->
                <div
                  v-if="configuringSourceId === src.id && findPluginManifestForSource(src)"
                  class="mt-3 space-y-2.5 border-t border-[var(--border)] pt-3"
                >
                  <PluginConfigForm
                    :manifest="findPluginManifestForSource(src)!"
                    :locale="locale"
                    :source-id="src.id"
                    :model-value="editPluginConfig"
                    :window-past-days="editPluginPastDays"
                    :window-future-days="editPluginFutureDays"
                    :allow-insecure-tls="editPluginAllowInsecureTls"
                    @update:model-value="editPluginConfig = $event"
                    @update:window-past-days="editPluginPastDays = $event"
                    @update:window-future-days="editPluginFutureDays = $event"
                    @update:allow-insecure-tls="editPluginAllowInsecureTls = $event"
                  />
                  <div class="flex justify-end gap-2">
                    <button
                      type="button"
                      class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                      @click="configuringSourceId = null"
                    >
                      {{ t('editor.cancel') }}
                    </button>
                    <button
                      type="button"
                      :disabled="savingPluginConfig"
                      class="rounded-xl bg-[var(--accent)] px-3 py-1 text-[11px] font-medium text-white hover:bg-[var(--accent-hover)] disabled:opacity-50"
                      @click="savePluginSourceConfig(src)"
                    >
                      {{ t('settings.pluginSaveConfig') }}
                    </button>
                  </div>
                </div>

                <!-- Inline Plugin Sync Logs Viewer -->
                <div
                  v-if="logsSourceId === src.id"
                  class="mt-2.5 border-t border-[var(--border)] pt-2.5"
                >
                  <div class="mb-1 text-[10px] font-medium text-[var(--ink-muted)]">
                    {{ t('settings.pluginLogsHeading', { count: activeSourceLogs.length }) }}
                  </div>
                  <div
                    v-if="loadingLogs"
                    class="py-2 text-center text-[11px] text-[var(--ink-muted)]"
                  >
                    ...
                  </div>
                  <div
                    v-else-if="activeSourceLogs.length === 0"
                    class="py-2 text-center text-[11px] text-[var(--ink-muted)]"
                  >
                    {{ t('settings.pluginNoLogs') }}
                  </div>
                  <div
                    v-else
                    class="max-h-32 space-y-0.5 overflow-y-auto rounded-lg border border-[var(--border)] bg-[var(--surface)] p-2 font-mono text-[10px] text-[var(--ink-secondary)]"
                  >
                    <div v-for="(entry, idx) in activeSourceLogs" :key="idx" class="break-all">
                      <span class="opacity-60">
                        {{ new Date(entry.timestamp * 1000).toLocaleTimeString(locale) }}
                      </span>
                      <span class="mx-1 uppercase opacity-75">[{{ entry.level }}]</span>
                      <span>{{ entry.message }}</span>
                    </div>
                  </div>
                </div>
              </li>

              <li
                v-if="sources.length === 0 && !showAddForm"
                class="rounded-xl border border-dashed border-[var(--border-strong)] py-10 text-center text-[var(--ink-muted)]"
              >
                {{ t('settings.noSources') }}
              </li>
            </ul>
          </div>

          <!-- Tab 4: Source Plugins -->
          <PluginsTab
            v-else-if="activeTab === 'plugins'"
            :locale="locale"
            :plugin-data="pluginData"
            @updated="pluginData = $event; loadAll()"
            @create-source="handleCreateSourceFromPlugin"
            @toast="(msg) => showToast(msg)"
          />

          <!-- Tab 5: Local HTTP Push API & MCP & AI Model -->
          <div v-else-if="activeTab === 'push' && settings" class="space-y-3.5">
            <!-- AI Model Configuration (OpenAI-compatible) -->
            <section class="space-y-2.5 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-3.5">
              <div class="flex items-center justify-between gap-2">
                <div>
                  <div class="flex items-center gap-1 font-medium text-[var(--ink-strong)]">
                    <span>{{ t('settings.aiTitle') }}</span>
                    <InfoTooltip :text="t('settings.aiTip')" />
                  </div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    {{ t('settings.aiSub') }}
                  </div>
                </div>
                <div class="flex shrink-0 items-center gap-1.5">
                  <button
                    type="button"
                    :disabled="testingAi"
                    class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-50"
                    @click="handleTestAiConnection"
                  >
                    {{ testingAi ? t('settings.pluginTesting') : t('settings.aiTestBtn') }}
                  </button>
                  <button
                    type="button"
                    class="rounded-xl bg-[var(--accent)] px-3 py-1 text-[11px] font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
                    @click="handleSaveAiSettings"
                  >
                    {{ t('settings.apply') }}
                  </button>
                </div>
              </div>

              <div class="grid grid-cols-2 gap-2 text-[11px]">
                <label class="space-y-1 text-[var(--ink-secondary)]">
                  <span>{{ t('settings.aiBaseUrl') }}</span>
                  <input
                    v-model="settings.ai.base_url"
                    type="url"
                    placeholder="https://api.openai.com/v1"
                    class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  />
                </label>
                <label class="space-y-1 text-[var(--ink-secondary)]">
                  <span>{{ t('settings.aiModel') }}</span>
                  <input
                    v-model="settings.ai.model"
                    type="text"
                    placeholder="gpt-4o-mini / deepseek-chat"
                    class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                  />
                </label>
              </div>

              <label class="block space-y-1 text-[11px] text-[var(--ink-secondary)]">
                <span>{{ t('settings.aiApiKey') }}</span>
                <input
                  v-model="settings.ai.api_key"
                  type="password"
                  autocomplete="off"
                  :placeholder="t('settings.aiApiKeyPlaceholder')"
                  class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                />
              </label>

              <label class="block space-y-1 text-[11px] text-[var(--ink-secondary)]">
                <span>{{ t('settings.aiPromptLabel') }}</span>
                <textarea
                  v-model="settings.ai.report_prompt"
                  rows="2"
                  :placeholder="t('settings.aiPromptPlaceholder')"
                  class="w-full resize-none rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                />
              </label>
            </section>

            <section class="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
              <div class="flex items-center justify-between px-3.5 py-2.5">
                <div>
                  <div class="flex items-center gap-1 font-medium text-[var(--ink-strong)]">
                    <span>{{ t('settings.enableLocalService') }}</span>
                    <InfoTooltip :text="t('settings.enableLocalServiceTip')" />
                  </div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    {{ t('settings.enableLocalServiceSub') }}
                  </div>
                </div>
                <ToggleSwitch
                  :model-value="settings.local_push.enabled"
                  :aria-label="t('settings.enableLocalService')"
                  @update:model-value="handleToggleLocalPush"
                />
              </div>

              <div class="space-y-2 px-3.5 py-2.5 text-[11px]">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-[var(--ink-muted)]">{{ t('settings.mcpEndpoint') }}</span>
                  <code class="rounded-md bg-[var(--recessed)] px-2 py-0.5 font-mono text-[var(--accent-ink)]">
                    http://127.0.0.1:{{ settings.local_push.port }}/mcp
                  </code>
                </div>
                <div class="flex items-center justify-between gap-2">
                  <span class="text-[var(--ink-muted)]">{{ t('settings.pushApi') }}</span>
                  <code class="rounded-md bg-[var(--recessed)] px-2 py-0.5 font-mono text-[var(--ink-secondary)]">
                    http://127.0.0.1:{{ settings.local_push.port }}/api/v1
                  </code>
                </div>
                <div class="flex items-center justify-between gap-2">
                  <span class="shrink-0 text-[var(--ink-muted)]">{{ t('settings.accessKey') }}</span>
                  <div class="flex min-w-0 items-center gap-1.5">
                    <code class="max-w-48 truncate rounded-md bg-[var(--recessed)] px-2 py-0.5 font-mono text-[var(--ink-secondary)]">
                      {{ settings.local_push.token }}
                    </code>
                    <button
                      type="button"
                      class="rounded-md border border-[var(--border)] bg-[var(--surface)] px-2 py-0.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                      :title="t('settings.copyToken')"
                      @click="copyToken"
                    >
                      <Check v-if="copiedToken" class="inline h-3 w-3 text-[var(--sage)]" />
                      <Copy v-else class="inline h-3 w-3" />
                    </button>
                    <button
                      type="button"
                      class="rounded-md border border-[var(--border)] bg-[var(--surface)] px-2 py-0.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                      @click="handleRegenerateToken"
                    >
                      {{ t('settings.reset') }}
                    </button>
                  </div>
                </div>
              </div>
            </section>

            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <div class="flex rounded-xl bg-[var(--recessed)] p-0.5 text-[11px]">
                  <button
                    type="button"
                    class="rounded-lg px-2.5 py-0.5 font-medium transition"
                    :class="
                      apiSnippetTab === 'mcp'
                        ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                        : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
                    "
                    @click="apiSnippetTab = 'mcp'"
                  >
                    {{ t('settings.mcpConfigTab') }}
                  </button>
                  <button
                    type="button"
                    class="rounded-lg px-2.5 py-0.5 font-medium transition"
                    :class="
                      apiSnippetTab === 'http'
                        ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                        : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
                    "
                    @click="apiSnippetTab = 'http'"
                  >
                    {{ t('settings.httpPushTab') }}
                  </button>
                </div>

                <button
                  v-if="apiSnippetTab === 'mcp'"
                  type="button"
                  class="flex items-center gap-1 rounded-md border border-[var(--border)] bg-[var(--surface)] px-2 py-0.5 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                  @click="copyMcpConfig"
                >
                  <Check v-if="copiedMcp" class="h-3 w-3 text-[var(--sage)]" />
                  <Copy v-else class="h-3 w-3" />
                  <span>{{ copiedMcp ? t('settings.copied') : t('settings.copyConfig') }}</span>
                </button>
              </div>

              <pre
                v-if="apiSnippetTab === 'mcp'"
                class="overflow-x-auto rounded-xl border border-[var(--border)] bg-[var(--recessed)] p-3 font-mono text-[10px] leading-relaxed text-[var(--ink-secondary)]"
              >{{ mcpConfigSnippet() }}</pre>

              <pre
                v-else
                class="overflow-x-auto rounded-xl border border-[var(--border)] bg-[var(--recessed)] p-3 font-mono text-[10px] leading-relaxed text-[var(--ink-secondary)]"
              >curl -X POST http://127.0.0.1:{{ settings.local_push.port }}/api/v1/sources/&lt;source_id&gt;/items \
  -H "Authorization: Bearer {{ settings.local_push.token }}" \
  -H "Content-Type: application/json" \
  -d '{"items":[{"external_id":"demo-1","title":"{{ t('settings.samplePushTitle') }}","schedule":{"kind":"none"}}]}'</pre>
            </section>

            <!-- PecoFence Local Plugin Integration -->
            <section
              v-if="!isPecoFenceRuntime()"
              class="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-3.5 py-3 space-y-2"
            >
              <div class="flex items-center justify-between gap-3">
                <div class="min-w-0">
                  <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.pecofenceTitle') }}</div>
                  <div class="mt-0.5 text-[11px] text-[var(--ink-muted)]">{{ t('settings.pecofenceSub') }}</div>
                </div>
                <button
                  type="button"
                  class="shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1.5 text-[11px] font-medium text-[var(--ink-strong)] transition hover:bg-[var(--recessed)]"
                  @click="handleOpenPecoFencePluginDir"
                >
                  {{ t('settings.pecofenceOpenDir') }}
                </button>
              </div>
              <div class="text-[11px] text-[var(--ink-muted)]">
                {{ t('settings.pecofencePortHint') }}
              </div>
            </section>
          </div>

          <!-- Tab 6: About & Check for Updates -->
          <div v-else-if="activeTab === 'about'" class="space-y-4">
            <section class="flex items-center justify-between gap-4 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-4">
              <div class="flex items-center gap-3">
                <img
                  src="/icon.svg"
                  :alt="t('app.name')"
                  class="h-12 w-12 shrink-0 select-none"
                  draggable="false"
                />
                <div class="min-w-0">
                  <div class="flex items-center gap-2">
                    <span class="font-editorial text-sm font-semibold text-[var(--ink-strong)]">
                      {{ t('app.name') }}
                    </span>
                    <span class="tabular-nums rounded-md bg-[var(--recessed)] px-1.5 py-0.5 font-mono text-[10px] font-medium text-[var(--ink-secondary)]">
                      v{{ updateResult?.current_version ?? APP_VERSION }}
                    </span>
                  </div>
                  <p class="mt-0.5 text-[11px] text-[var(--ink-muted)]">
                    {{ t('settings.about.tagline') }}
                  </p>
                </div>
              </div>

              <button
                type="button"
                :disabled="checkingUpdate"
                class="flex shrink-0 items-center gap-1.5 rounded-xl bg-[var(--accent)] px-3 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)] disabled:opacity-60"
                @click="handleCheckUpdates"
              >
                <RefreshCw class="h-3.5 w-3.5" :class="checkingUpdate ? 'animate-spin' : ''" />
                <span>{{ checkingUpdate ? t('settings.about.checking') : t('settings.about.checkUpdate') }}</span>
              </button>
            </section>

            <!-- Update Check Status Banner -->
            <section
              v-if="updateResult"
              :role="updateResult.has_update ? 'button' : undefined"
              :tabindex="updateResult.has_update ? 0 : undefined"
              class="rounded-xl border p-3.5 transition"
              :class="
                updateResult.has_update
                  ? 'cursor-pointer border-[var(--accent-border)] bg-[var(--accent-soft)] hover:opacity-90'
                  : 'border-[var(--sage-border)] bg-[var(--sage-soft)]'
              "
              @click="updateResult.has_update && openExternalUrl(updateResult.release_url)"
              @keydown.enter="updateResult.has_update && openExternalUrl(updateResult.release_url)"
            >
              <div class="flex items-center justify-between gap-3">
                <div class="flex items-center gap-2">
                  <Download
                    v-if="updateResult.has_update"
                    class="h-4 w-4 shrink-0 text-[var(--accent-ink)]"
                  />
                  <Check v-else class="h-4 w-4 shrink-0 text-[var(--sage-ink)]" />
                  <span
                    class="font-medium"
                    :class="updateResult.has_update ? 'text-[var(--accent-ink)]' : 'text-[var(--sage-ink)]'"
                  >
                    {{
                      updateResult.has_update
                        ? t('settings.about.newVersion', { version: updateResult.latest_version })
                        : `${t('settings.about.upToDate')} (v${updateResult.current_version})`
                    }}
                  </span>
                </div>

                <span
                  v-if="updateResult.has_update"
                  class="shrink-0 text-[11px] font-medium text-[var(--accent-ink)]"
                >
                  {{ t('settings.about.download') }}
                </span>
              </div>

              <p
                v-if="updateResult.has_update && updateResult.release_notes"
                class="mt-2 max-h-24 overflow-y-auto whitespace-pre-wrap text-[11px] leading-relaxed text-[var(--ink-secondary)]"
              >
                {{ updateResult.release_notes }}
              </p>
            </section>

            <section
              v-else-if="updateError"
              class="rounded-xl border border-[#C5503B]/30 bg-[#C5503B]/10 px-3.5 py-2.5 text-[11px] text-[#C5503B]"
            >
              {{ t('settings.about.checkFailed') }}
            </section>

            <!-- Clickable Project Links (no trailing icon buttons) -->
            <section class="divide-y divide-[var(--border)] overflow-hidden rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
              <div
                role="button"
                tabindex="0"
                class="cursor-pointer px-3.5 py-3 transition hover:bg-[var(--recessed)]/60"
                @click="openExternalUrl(GITHUB_REPO_URL)"
                @keydown.enter="openExternalUrl(GITHUB_REPO_URL)"
              >
                <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.about.repo') }}</div>
                <div class="mt-0.5 text-[11px] text-[var(--ink-muted)]">{{ GITHUB_REPO_URL }}</div>
              </div>

              <div
                role="button"
                tabindex="0"
                class="cursor-pointer px-3.5 py-3 transition hover:bg-[var(--recessed)]/60"
                @click="openExternalUrl(GITHUB_RELEASES_URL)"
                @keydown.enter="openExternalUrl(GITHUB_RELEASES_URL)"
              >
                <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.about.releases') }}</div>
              </div>

              <div
                role="button"
                tabindex="0"
                class="cursor-pointer px-3.5 py-3 transition hover:bg-[var(--recessed)]/60"
                @click="openExternalUrl(GITHUB_ISSUES_URL)"
                @keydown.enter="openExternalUrl(GITHUB_ISSUES_URL)"
              >
                <div class="font-medium text-[var(--ink-strong)]">{{ t('settings.about.issues') }}</div>
              </div>
            </section>
          </div>
        </div>

        <!-- Subtle floating toast inside fixed modal (never shifts layout) -->
        <div
          v-if="toast"
          class="pointer-events-none absolute right-5 bottom-4 rounded-xl border border-[var(--border-strong)] bg-[var(--surface-subtle)] px-3 py-1.5 text-[11px] font-medium text-[var(--ink-strong)] shadow-lg"
        >
          {{ toast }}
        </div>
      </div>
    </div>
  </div>
  </Transition>
</template>
