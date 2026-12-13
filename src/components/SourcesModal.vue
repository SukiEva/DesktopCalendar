<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import {
  Bell,
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  Download,
  Globe,
  Info,
  Monitor,
  Moon,
  Palette,
  Pencil,
  Plus,
  RefreshCw,
  Search,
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
  checkForUpdates,
  createSource,
  deleteSource,
  getPlatformCapabilities,
  getSettings,
  importLocalFile,
  listSources,
  listSystemFonts,
  onSettingsChanged,
  openExternalUrl,
  regeneratePushToken,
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
  type RemindMinutes,
  type SourceType,
  type SourceView,
  type SystemFont,
  type ThemeMode,
} from '@/types/domain';

const props = defineProps<{
  open: boolean;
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

type SettingsTab = 'general' | 'appearance' | 'reminders' | 'sources' | 'push' | 'about';

const activeTab = ref<SettingsTab>('general');
const sources = ref<SourceView[]>([]);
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
  const [srcList, cfg] = await Promise.all([listSources(), getSettings()]);
  sources.value = srcList;
  settings.value = cfg;
}

let unlistenSettingsChanged: (() => void) | null = null;

onMounted(async () => {
  platformCaps.value = await getPlatformCapabilities();
  unlistenSettingsChanged = await onSettingsChanged(() => {
    if (props.open) {
      void loadAll();
    }
  });
});

onUnmounted(() => {
  unlistenSettingsChanged?.();
});

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      toast.value = '';
      showAddForm.value = false;
      loadAll();
    }
  },
  { immediate: true },
);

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

async function copyToken() {
  if (!settings.value) return;
  await navigator.clipboard.writeText(settings.value.local_push.token);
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
  await navigator.clipboard.writeText(snippet);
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
          window_past_days: 7,
          window_future_days: 30,
          default_important: false,
          default_urgent: false,
          show_in_todos: false,
        }
      : newType.value === 'outlook_local'
        ? {
            poll_interval_minutes: newPollMinutes.value,
            window_past_days: 7,
            window_future_days: 30,
            exclude_declined: true,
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
          : {
              default_important: false,
              default_urgent: false,
              show_in_todos: true,
            };

  await createSource({
    name: newName.value.trim(),
    source_type: newType.value,
    enabled: newAutoSync.value,
    config_json: config,
  });

  newName.value = '';
  newUrl.value = '';
  newAutoSync.value = true;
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
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-xs"
    :style="{ backgroundColor: 'var(--overlay-bg)' }"
    @click.self="emit('close')"
  >
    <!-- Fixed-size modern sidebar settings modal (680 x 500, never resizes across tabs) -->
    <div
      data-settings-dialog="true"
      class="flex h-[500px] max-h-[88vh] w-[680px] max-w-[94vw] overflow-hidden rounded-2xl border border-[var(--border-strong)] bg-[var(--surface)] text-[var(--ink)] shadow-2xl"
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
                  v-model="newType"
                  class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
                >
                  <option value="ics">{{ t('settings.typeIcs') }}</option>
                  <option value="http_pull">{{ t('settings.typeHttpPull') }}</option>
                  <option v-if="platformCaps.os === 'windows'" value="outlook_local">
                    {{ t('settings.typeOutlookLocal') }}
                  </option>
                </select>
              </div>

              <div class="space-y-2">
                <input
                  v-if="newType !== 'outlook_local'"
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
                <div
                  v-else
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
                <div class="flex items-center justify-between gap-2">
                  <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-1.5">
                      <input
                        v-if="editingSourceId === src.id"
                        ref="renameInputRef"
                        v-model="editingSourceName"
                        type="text"
                        class="w-44 rounded-lg border border-[var(--accent)] bg-[var(--surface)] px-2 py-0.5 text-xs font-semibold text-[var(--ink-strong)] outline-none"
                        @keydown.enter.prevent="commitRenameSource(src)"
                        @keydown.escape.prevent="cancelRenameSource"
                        @blur="commitRenameSource(src)"
                      />
                      <template v-else>
                        <button
                          type="button"
                          class="max-w-[180px] truncate text-left font-semibold text-[var(--ink-strong)] transition hover:text-[var(--accent-ink)]"
                          :title="t('settings.renameSource')"
                          @click="startRenameSource(src)"
                        >
                          {{ src.name }}
                        </button>
                        <button
                          type="button"
                          class="rounded-md p-0.5 text-[var(--ink-faint)] opacity-0 transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] group-hover:opacity-100"
                          :title="t('settings.renameSource')"
                          @click="startRenameSource(src)"
                        >
                          <Pencil class="h-3 w-3" />
                        </button>
                      </template>
                      <span class="shrink-0 rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--ink-secondary)]">
                        {{ sourceTypeLabel(src) }}
                      </span>
                    </div>
                    <div
                      v-if="src.source_type === 'local_push'"
                      class="mt-0.5 font-mono text-[10px] text-[var(--ink-muted)]"
                    >
                      ID: {{ src.id }}
                    </div>
                    <p v-if="src.last_sync_error" class="mt-1 text-[11px] text-[#C5503B]">
                      {{ t('settings.syncError', { msg: src.last_sync_error }) }}
                    </p>
                    <p v-else-if="src.last_sync_at" class="tabular-nums mt-1 text-[11px] text-[var(--ink-muted)]">
                      {{ t('settings.lastSync', { time: new Date(src.last_sync_at * 1000).toLocaleString(locale) }) }}
                    </p>
                  </div>

                  <div class="flex shrink-0 items-center gap-2.5">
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
                    <button
                      v-if="src.source_type !== 'local_push' && !isLocalImportSource(src)"
                      type="button"
                      :disabled="syncingId === src.id"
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
              </li>

              <li
                v-if="sources.length === 0 && !showAddForm"
                class="rounded-xl border border-dashed border-[var(--border-strong)] py-10 text-center text-[var(--ink-muted)]"
              >
                {{ t('settings.noSources') }}
              </li>
            </ul>
          </div>

          <!-- Tab 4: Local HTTP Push API & MCP -->
          <div v-else-if="activeTab === 'push' && settings" class="space-y-3.5">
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
</template>
