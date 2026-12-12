<script setup lang="ts">
import { ref, watch } from 'vue';
import {
  Bell,
  Check,
  Copy,
  Globe,
  Monitor,
  Moon,
  Palette,
  Plus,
  RefreshCw,
  Sun,
  Terminal,
  Trash2,
  X,
} from 'lucide-vue-next';
import InfoTooltip from '@/components/InfoTooltip.vue';
import { DARK_THEME_PRESETS, LIGHT_THEME_PRESETS } from '@/themes/presets';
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
import type { AppSettings, RemindMinutes, SourceType, SourceView, ThemeMode } from '@/types/domain';

const props = defineProps<{
  open: boolean;
  themeMode: ThemeMode;
  lightTheme: string;
  darkTheme: string;
}>();

const emit = defineEmits<{
  close: [];
  synced: [];
  'update:themeMode': [mode: ThemeMode];
  'update:lightTheme': [id: string];
  'update:darkTheme': [id: string];
}>();

type SettingsTab = 'appearance' | 'reminders' | 'sources' | 'push';

const activeTab = ref<SettingsTab>('appearance');
const sources = ref<SourceView[]>([]);
const settings = ref<AppSettings | null>(null);
const syncingId = ref<string | null>(null);
const copiedToken = ref(false);
const toast = ref('');
let toastTimer: number | null = null;

// New source form
const showAddForm = ref(false);
const newName = ref('');
const newType = ref<SourceType>('ics');
const newUrl = ref('');
const newPollMinutes = ref(15);

const NAV_ITEMS: Array<{
  id: SettingsTab;
  label: string;
  title: string;
  subtitle: string;
}> = [
  {
    id: 'appearance',
    label: '外观与常规',
    title: '外观与常规',
    subtitle: '主题配色、开机自启与全局快捷键',
  },
  {
    id: 'reminders',
    label: '提醒通知',
    title: '提醒通知',
    subtitle: '仅对定时排期生效，启动时不补发已错过提醒',
  },
  {
    id: 'sources',
    label: '外部来源',
    title: '外部来源',
    subtitle: '接入 ICS 日历订阅、自定义 HTTP 拉取或本机推送目标',
  },
  {
    id: 'push',
    label: '本机推送 API',
    title: '本机 HTTP 推送服务',
    subtitle: '仅监听 127.0.0.1 回环地址，供脚本或 AI Agent 推送待办',
  },
];

const REMIND_OPTIONS: Array<{ value: RemindMinutes | null; label: string }> = [
  { value: null, label: '不提醒' },
  { value: 0, label: '准时' },
  { value: 5, label: '提前 5 分钟' },
  { value: 10, label: '提前 10 分钟' },
  { value: 15, label: '提前 15 分钟' },
  { value: 30, label: '提前 30 分钟' },
  { value: 60, label: '提前 1 小时' },
];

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

async function persistSettings(successMsg = '设置已保存') {
  if (!settings.value) return;
  settings.value.window.theme_mode = props.themeMode;
  settings.value.window.light_theme = props.lightTheme;
  settings.value.window.dark_theme = props.darkTheme;
  settings.value = await updateSettings(settings.value);
  showToast(successMsg);
}

function selectedLightName(): string {
  return LIGHT_THEME_PRESETS.find((t) => t.id === props.lightTheme)?.name ?? '';
}

function selectedDarkName(): string {
  return DARK_THEME_PRESETS.find((t) => t.id === props.darkTheme)?.name ?? '';
}

async function toggleAutostart() {
  if (!settings.value) return;
  settings.value.general.autostart = !settings.value.general.autostart;
  await persistSettings(settings.value.general.autostart ? '已开启开机自启' : '已关闭开机自启');
}

async function handleToggleLocalPush() {
  if (!settings.value) return;
  settings.value.local_push.enabled = !settings.value.local_push.enabled;
  await persistSettings(
    settings.value.local_push.enabled ? '本机 HTTP 推送服务已启动' : '本机 HTTP 推送服务已关闭',
  );
}

async function handleRegenerateToken() {
  if (!settings.value) return;
  const token = await regeneratePushToken();
  settings.value = {
    ...settings.value,
    local_push: { ...settings.value.local_push, token },
  };
  showToast('已重置 Bearer Token');
}

async function copyToken() {
  if (!settings.value) return;
  await navigator.clipboard.writeText(settings.value.local_push.token);
  copiedToken.value = true;
  showToast('Token 已复制');
  setTimeout(() => {
    copiedToken.value = false;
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
        }
      : newType.value === 'http_pull'
        ? {
            url: newUrl.value.trim(),
            method: 'GET',
            headers: {},
            poll_interval_minutes: newPollMinutes.value,
            default_important: false,
            default_urgent: false,
          }
        : {
            default_important: false,
            default_urgent: false,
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
  showToast('来源已添加');
}

async function handleToggleEnabled(src: SourceView) {
  await updateSource({ id: src.id, enabled: !src.enabled });
  await loadAll();
}

async function handleDeleteSource(id: string) {
  await deleteSource(id);
  await loadAll();
  emit('synced');
  showToast('来源已删除');
}

async function handleSyncNow(id: string) {
  syncingId.value = id;
  try {
    const report = await triggerSourceSync(id);
    showToast(`同步完成：新增 ${report.created} · 更新 ${report.updated} · 清理 ${report.deleted}`);
    await loadAll();
    emit('synced');
  } catch (err) {
    showToast(`同步失败：${String(err)}`);
    await loadAll();
  } finally {
    syncingId.value = null;
  }
}

function sourceTypeLabel(t: SourceType): string {
  switch (t) {
    case 'ics':
      return 'ICS 订阅';
    case 'http_pull':
      return 'HTTP 拉取';
    case 'local_push':
      return '本机推送';
  }
}

function currentNavMeta() {
  return NAV_ITEMS.find((n) => n.id === activeTab.value) ?? NAV_ITEMS[0];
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
          <h3 class="font-editorial text-base font-semibold text-[var(--ink-strong)]">设置</h3>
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
            <Palette
              v-if="item.id === 'appearance'"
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
          DesktopCalendar v0.1.0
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
            title="关闭设置"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </header>

        <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4 text-xs">
          <!-- Tab 1: Appearance & General -->
          <div v-if="activeTab === 'appearance' && settings" class="space-y-4">
            <!-- Appearance Mode Selector -->
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="flex items-center gap-1 text-[11px] font-semibold text-[var(--ink-secondary)]">
                  <span>外观模式</span>
                  <InfoTooltip text="浅色与深色可分别指定喜欢的配色主题；顶部栏深浅切换或跟随系统时，会自动在你选定的浅色与深色主题之间切换。" />
                </span>
              </div>
              <div class="grid grid-cols-3 gap-1.5 rounded-xl bg-[var(--recessed)] p-1">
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
                  <span>浅色</span>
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
                  <span>深色</span>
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
                  <span>跟随系统</span>
                </button>
              </div>
            </section>

            <!-- Light Theme Presets -->
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--ink-secondary)]">
                  <Sun class="h-3 w-3 text-[var(--accent)]" />
                  <span>浅色主题</span>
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
                      {{ preset.name }}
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
                  <span>深色主题</span>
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
                      {{ preset.name }}
                    </span>
                    <Check
                      v-if="darkTheme === preset.id"
                      class="h-3 w-3 shrink-0 text-[var(--accent)]"
                    />
                  </div>
                </button>
              </div>
            </section>

            <section class="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
              <div class="flex items-center justify-between px-3.5 py-3">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">开机自动启动</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">登录系统后自动嵌入桌面运行</div>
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
                  <div class="font-medium text-[var(--ink-strong)]">浮起 / 嵌入桌面快捷键</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">全屏工作时快速唤出或沉回桌面</div>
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
                    @click="persistSettings('快捷键已更新')"
                  >
                    应用
                  </button>
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 2: Reminders -->
          <div v-else-if="activeTab === 'reminders' && settings" class="space-y-4">
            <section class="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
              <div class="flex items-center justify-between gap-4 px-3.5 py-3.5">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">新建会议默认提醒</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    手动新建及 ICS/外部同步导入的会议都会套用此默认值
                  </div>
                </div>
                <select
                  v-model="settings.reminders.default_meeting_minutes"
                  class="w-36 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                  @change="persistSettings('默认会议提醒已更新')"
                >
                  <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                    {{ opt.label }}
                  </option>
                </select>
              </div>

              <div class="flex items-center justify-between gap-4 px-3.5 py-3.5">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">新建任务默认提醒</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    仅对「定时」排期的任务生效，全天和无排期任务不提醒
                  </div>
                </div>
                <select
                  v-model="settings.reminders.default_task_minutes"
                  class="w-36 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                  @change="persistSettings('默认任务提醒已更新')"
                >
                  <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                    {{ opt.label }}
                  </option>
                </select>
              </div>
            </section>
          </div>

          <!-- Tab 3: External Sources -->
          <div v-else-if="activeTab === 'sources'" class="space-y-3">
            <div class="flex items-center justify-between">
              <span class="flex items-center gap-1 text-[11px] text-[var(--ink-muted)]">
                <span>已配置 {{ sources.length }} 个来源</span>
                <InfoTooltip text="单向流入：外部来源仅更新标题、排期、类型与链接；你在本地整理的四象限、备注、提醒和完成状态不会被覆盖，也不会回写到外部系统。" />
              </span>
              <button
                type="button"
                class="flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 font-medium text-white transition hover:bg-[var(--accent-hover)]"
                @click="showAddForm = !showAddForm"
              >
                <Plus class="h-3.5 w-3.5" />
                <span>新增来源</span>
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
                  placeholder="来源名称（如 Outlook 日历）"
                  class="rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                />
                <select
                  v-model="newType"
                  class="rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                >
                  <option value="ics">通用 ICS 订阅</option>
                  <option value="http_pull">自定义 HTTP 拉取</option>
                  <option value="local_push">本机 HTTP 推送</option>
                </select>
              </div>

              <div v-if="newType !== 'local_push'" class="flex gap-2">
                <input
                  v-model="newUrl"
                  type="url"
                  required
                  :placeholder="
                    newType === 'ics'
                      ? 'https://.../calendar.ics'
                      : 'https://your-api.example.com/todos'
                  "
                  class="flex-1 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                />
                <input
                  v-model.number="newPollMinutes"
                  type="number"
                  min="1"
                  max="1440"
                  class="w-20 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2 py-1.5 text-[var(--ink)] outline-none"
                  title="轮询周期（分钟）"
                />
              </div>

              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  class="rounded-lg px-2.5 py-1 text-[var(--ink-muted)] hover:bg-[var(--recessed)]"
                  @click="showAddForm = false"
                >
                  取消
                </button>
                <button
                  type="submit"
                  class="rounded-lg bg-[var(--accent)] px-3 py-1 font-medium text-white hover:bg-[var(--accent-hover)]"
                >
                  创建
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
                    <div class="mt-0.5 font-mono text-[10px] text-[var(--ink-muted)]">{{ src.id }}</div>
                    <p v-if="src.last_sync_error" class="mt-1 text-[11px] text-[#C5503B]">
                      错误：{{ src.last_sync_error }}
                    </p>
                    <p v-else-if="src.last_sync_at" class="tabular-nums mt-1 text-[11px] text-[var(--ink-muted)]">
                      最近同步：{{ new Date(src.last_sync_at * 1000).toLocaleString() }}
                    </p>
                  </div>

                  <div class="flex items-center gap-1.5">
                    <button
                      v-if="src.source_type !== 'local_push'"
                      type="button"
                      :disabled="syncingId === src.id"
                      class="rounded-lg border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)] disabled:opacity-50"
                      title="立即同步"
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
                      {{ src.enabled ? '已启用' : '已停用' }}
                    </button>
                    <button
                      type="button"
                      class="rounded-lg p-1.5 text-[var(--ink-faint)] hover:bg-[#C5503B]/10 hover:text-[#C5503B]"
                      title="删除来源"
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
                暂无外部来源，点击右上角「新增来源」接入 Outlook ICS 或自定义接口
              </li>
            </ul>
          </div>

          <!-- Tab 4: Local HTTP Push API -->
          <div v-else-if="activeTab === 'push' && settings" class="space-y-4">
            <section class="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)]">
              <div class="flex items-center justify-between px-3.5 py-3">
                <div>
                  <div class="font-medium text-[var(--ink-strong)]">启用本机 HTTP 推送服务</div>
                  <div class="text-[11px] text-[var(--ink-muted)]">
                    仅监听 127.0.0.1 回环地址，需携带 Bearer Token 鉴权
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

              <div class="space-y-2.5 px-3.5 py-3 text-[11px]">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-[var(--ink-muted)]">监听地址</span>
                  <code class="rounded-md bg-[var(--recessed)] px-2 py-0.5 font-mono text-[var(--accent-ink)]">
                    http://127.0.0.1:{{ settings.local_push.port }}/api/v1
                  </code>
                </div>
                <div class="flex items-center justify-between gap-2">
                  <span class="shrink-0 text-[var(--ink-muted)]">Bearer Token</span>
                  <div class="flex min-w-0 items-center gap-1.5">
                    <code class="max-w-52 truncate rounded-md bg-[var(--recessed)] px-2 py-0.5 font-mono text-[var(--ink-secondary)]">
                      {{ settings.local_push.token }}
                    </code>
                    <button
                      type="button"
                      class="rounded-md border border-[var(--border)] bg-[var(--surface)] px-2 py-0.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                      title="复制 Token"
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
                      重置
                    </button>
                  </div>
                </div>
              </div>
            </section>

            <section class="space-y-1.5">
              <div class="flex items-center gap-1 text-[11px] font-medium text-[var(--ink-secondary)]">
                <span>快速推送示例</span>
                <InfoTooltip text="POST /items 为增量推送，不删除其他项；PUT /snapshot 为全量快照对齐；DELETE /items/{external_id} 删除单条。" />
              </div>
              <pre class="overflow-x-auto rounded-xl border border-[var(--border)] bg-[var(--recessed)] p-3 font-mono text-[10px] leading-relaxed text-[var(--ink-secondary)]">curl -X POST http://127.0.0.1:{{ settings.local_push.port }}/api/v1/sources/&lt;source_id&gt;/items \
  -H "Authorization: Bearer {{ settings.local_push.token }}" \
  -H "Content-Type: application/json" \
  -d '{"items":[{"external_id":"demo-1","title":"测试推送","schedule":{"kind":"none"}}]}'</pre>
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
