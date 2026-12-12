<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  Bell,
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  Globe,
  Monitor,
  Moon,
  Palette,
  Plus,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Sun,
  Terminal,
  Trash2,
  X,
} from 'lucide-vue-next';
import InfoTooltip from '@/components/InfoTooltip.vue';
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
  createSource,
  deleteSource,
  getSettings,
  listSources,
  regeneratePushToken,
  triggerSourceSync,
  updateSettings,
  updateSource,
} from '@/api/tauri';
import {
  sourceShowsInTodos,
  type AppSettings,
  type Locale,
  type RemindMinutes,
  type SourceType,
  type SourceView,
  type ThemeMode,
} from '@/types/domain';

const props = defineProps<{
  open: boolean;
  themeMode: ThemeMode;
  lightTheme: string;
  darkTheme: string;
  locale: Locale;
}>();

const emit = defineEmits<{
  close: [];
  synced: [];
  'update:themeMode': [mode: ThemeMode];
  'update:lightTheme': [id: string];
  'update:darkTheme': [id: string];
  'update:locale': [locale: Locale];
}>();

type SettingsTab = 'general' | 'appearance' | 'reminders' | 'sources' | 'push';

const activeTab = ref<SettingsTab>('general');
const sources = ref<SourceView[]>([]);
const settings = ref<AppSettings | null>(null);
const syncingId = ref<string | null>(null);
const addingPresetId = ref<string | null>(null);
const showAllIcsPresets = ref(false);
const icsPresetSearch = ref('');
const copiedToken = ref(false);
const copiedMcp = ref(false);
const apiSnippetTab = ref<'mcp' | 'http'>('mcp');
const toast = ref('');
let toastTimer: number | null = null;

// New source form
const showAddForm = ref(false);
const newName = ref('');
const newType = ref<SourceType>('ics');
const newUrl = ref('');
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
    enabled: true,
    config_json: config,
  });

  newName.value = '';
  newUrl.value = '';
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

function sourceTypeLabel(tpe: SourceType): string {
  switch (tpe) {
    case 'ics':
      return t('settings.badgeIcs');
    case 'http_pull':
      return t('settings.badgeHttpPull');
    case 'local_push':
      return t('settings.badgeLocalPush');
  }
}

function currentNavMeta() {
  return NAV_ITEMS.value.find((n) => n.id === activeTab.value) ?? NAV_ITEMS.value[0];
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
              v-else
              class="h-3.5 w-3.5 shrink-0"
              :class="activeTab === item.id ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'"
            />
            <span class="truncate">{{ item.label }}</span>
          </button>
        </nav>

        <div class="mt-auto px-2 pb-1 text-[10px] text-[var(--ink-muted)]">
          {{ t('app.name') }} v0.1.0
        </div>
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
                <button
                  type="button"
                  role="switch"
                  :aria-checked="settings.general.autostart"
                  class="relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full transition-colors"
                  :class="settings.general.autostart ? 'bg-[var(--accent)]' : 'bg-[var(--border-strong)]'"
                  @click="toggleAutostart"
                >
                  <span
                    class="inline-block h-3.5 w-3.5 rounded-full bg-white shadow-xs transition-transform"
                    :class="settings.general.autostart ? 'translate-x-[18px]' : 'translate-x-[3px]'"
                  />
                </button>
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
                    class="w-40 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1 font-mono text-[11px] text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                  />
                  <button
                    type="button"
                    class="rounded-lg bg-[var(--accent)] px-2.5 py-1 font-medium text-white transition hover:bg-[var(--accent-hover)]"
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
                  class="w-36 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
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
                  class="w-36 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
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
              <button
                type="button"
                class="flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 font-medium text-white transition hover:bg-[var(--accent-hover)]"
                @click="showAddForm = !showAddForm"
              >
                <Plus class="h-3.5 w-3.5" />
                <span>{{ t('settings.customSource') }}</span>
              </button>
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
                  class="rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                />
                <select
                  v-model="newType"
                  class="rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                >
                  <option value="ics">{{ t('settings.typeIcs') }}</option>
                  <option value="http_pull">{{ t('settings.typeHttpPull') }}</option>
                  <option value="local_push">{{ t('settings.typeLocalPush') }}</option>
                </select>
              </div>

              <div v-if="newType !== 'local_push'" class="flex gap-2">
                <input
                  v-model="newUrl"
                  type="url"
                  required
                  :placeholder="
                    newType === 'ics'
                      ? t('settings.sourceUrlIcsPlaceholder')
                      : t('settings.sourceUrlPullPlaceholder')
                  "
                  class="flex-1 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                />
                <input
                  v-model.number="newPollMinutes"
                  type="number"
                  min="1"
                  max="1440"
                  class="w-20 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2 py-1.5 text-[var(--ink)] outline-none"
                  :title="t('settings.pollMinutesTitle')"
                />
              </div>

              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  class="rounded-lg px-2.5 py-1 text-[var(--ink-muted)] hover:bg-[var(--recessed)]"
                  @click="showAddForm = false"
                >
                  {{ t('editor.cancel') }}
                </button>
                <button
                  type="submit"
                  class="rounded-lg bg-[var(--accent)] px-3 py-1 font-medium text-white hover:bg-[var(--accent-hover)]"
                >
                  {{ t('editor.create') }}
                </button>
              </div>
            </form>

            <ul class="space-y-2">
              <li
                v-for="src in sources"
                :key="src.id"
                class="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-3"
              >
                <div class="flex items-center justify-between gap-2">
                  <div class="min-w-0">
                    <div class="flex items-center gap-2">
                      <span class="font-semibold text-[var(--ink-strong)]">{{ src.name }}</span>
                      <span class="rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--ink-secondary)]">
                        {{ sourceTypeLabel(src.source_type) }}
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

                  <div class="flex items-center gap-1.5">
                    <button
                      type="button"
                      class="rounded-lg border px-2 py-1 text-[10px] font-medium transition"
                      :class="
                        sourceShowsInTodos(src)
                          ? 'border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                          : 'border-[var(--border)] bg-[var(--surface)] text-[var(--ink-muted)] hover:text-[var(--ink)]'
                      "
                      :title="t('settings.showInTodosTitle')"
                      @click="handleToggleShowInTodos(src)"
                    >
                      {{ sourceShowsInTodos(src) ? t('settings.showInTodos') : t('settings.calendarOnly') }}
                    </button>
                    <button
                      v-if="src.source_type !== 'local_push'"
                      type="button"
                      :disabled="syncingId === src.id"
                      class="rounded-lg border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)] disabled:opacity-50"
                      :title="t('settings.syncNow')"
                      @click="handleSyncNow(src.id)"
                    >
                      <RefreshCw class="h-3.5 w-3.5" :class="syncingId === src.id ? 'animate-spin' : ''" />
                    </button>
                    <button
                      type="button"
                      class="rounded-lg px-2 py-1 text-[11px] font-medium"
                      :class="
                        src.enabled
                          ? 'bg-[var(--sage-soft)] text-[var(--sage-ink)]'
                          : 'bg-[var(--recessed)] text-[var(--ink-muted)]'
                      "
                      @click="handleToggleEnabled(src)"
                    >
                      {{ src.enabled ? t('settings.enabled') : t('settings.disabled') }}
                    </button>
                    <button
                      type="button"
                      class="rounded-lg p-1.5 text-[var(--ink-faint)] hover:bg-[#C5503B]/10 hover:text-[#C5503B]"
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
                <button
                  type="button"
                  role="switch"
                  :aria-checked="settings.local_push.enabled"
                  class="relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full transition-colors"
                  :class="settings.local_push.enabled ? 'bg-[var(--accent)]' : 'bg-[var(--border-strong)]'"
                  @click="handleToggleLocalPush"
                >
                  <span
                    class="inline-block h-3.5 w-3.5 rounded-full bg-white shadow-xs transition-transform"
                    :class="settings.local_push.enabled ? 'translate-x-[18px]' : 'translate-x-[3px]'"
                  />
                </button>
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
                <div class="flex rounded-lg bg-[var(--recessed)] p-0.5 text-[11px]">
                  <button
                    type="button"
                    class="rounded-md px-2.5 py-0.5 font-medium transition"
                    :class="
                      apiSnippetTab === 'mcp'
                        ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs'
                        : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
                    "
                    @click="apiSnippetTab = 'mcp'"
                  >
                    {{ t('settings.mcpConfigTab') }}
                  </button>
                  <button
                    type="button"
                    class="rounded-md px-2.5 py-0.5 font-medium transition"
                    :class="
                      apiSnippetTab === 'http'
                        ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs'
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
