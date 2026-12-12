<script setup lang="ts">
import { ref, watch } from 'vue';
import { Check, Copy, Plus, RefreshCw, Trash2, Webhook, X } from 'lucide-vue-next';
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
  theme: ThemeMode;
}>();

const emit = defineEmits<{
  close: [];
  synced: [];
  'update:theme': [theme: ThemeMode];
}>();

const THEME_OPTIONS: Array<{ value: ThemeMode; label: string }> = [
  { value: 'claude-light', label: 'Claude 暖白' },
  { value: 'claude-dark', label: 'Claude 暖黑' },
  { value: 'system', label: '跟随系统' },
];

const activeTab = ref<'sources' | 'general'>('sources');
const sources = ref<SourceView[]>([]);
const settings = ref<AppSettings | null>(null);
const syncingId = ref<string | null>(null);
const copiedToken = ref(false);
const message = ref('');

const REMIND_OPTIONS: Array<{ value: RemindMinutes | null; label: string }> = [
  { value: null, label: '不提醒' },
  { value: 0, label: '准时' },
  { value: 5, label: '提前 5 分钟' },
  { value: 10, label: '提前 10 分钟' },
  { value: 15, label: '提前 15 分钟' },
  { value: 30, label: '提前 30 分钟' },
  { value: 60, label: '提前 1 小时' },
];

// New source form
const showAddForm = ref(false);
const newName = ref('');
const newType = ref<SourceType>('ics');
const newUrl = ref('');
const newPollMinutes = ref(15);

async function loadAll() {
  const [srcList, cfg] = await Promise.all([listSources(), getSettings()]);
  sources.value = srcList;
  settings.value = cfg;
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      message.value = '';
      loadAll();
    }
  },
  { immediate: true },
);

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
}

async function handleToggleEnabled(src: SourceView) {
  await updateSource({ id: src.id, enabled: !src.enabled });
  await loadAll();
}

async function handleDeleteSource(id: string) {
  await deleteSource(id);
  await loadAll();
  emit('synced');
}

async function handleSyncNow(id: string) {
  syncingId.value = id;
  message.value = '';
  try {
    const report = await triggerSourceSync(id);
    message.value = `同步完成：新增 ${report.created}，更新 ${report.updated}，清理 ${report.deleted}`;
    await loadAll();
    emit('synced');
  } catch (err) {
    message.value = `同步失败：${String(err)}`;
    await loadAll();
  } finally {
    syncingId.value = null;
  }
}

async function handleToggleLocalPush() {
  if (!settings.value) return;
  const next: AppSettings = {
    ...settings.value,
    local_push: {
      ...settings.value.local_push,
      enabled: !settings.value.local_push.enabled,
    },
  };
  settings.value = await updateSettings(next);
}

async function handleSaveGeneralSettings() {
  if (!settings.value) return;
  settings.value = await updateSettings(settings.value);
  message.value = '常规与提醒设置已保存并立即生效';
}

async function handleRegenerateToken() {
  if (!settings.value) return;
  const token = await regeneratePushToken();
  settings.value = {
    ...settings.value,
    local_push: { ...settings.value.local_push, token },
  };
}

async function copyToken() {
  if (!settings.value) return;
  await navigator.clipboard.writeText(settings.value.local_push.token);
  copiedToken.value = true;
  setTimeout(() => {
    copiedToken.value = false;
  }, 1500);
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
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-xs"
    :style="{ backgroundColor: 'var(--overlay-bg)' }"
    @click.self="emit('close')"
  >
    <div class="flex max-h-[85vh] w-full max-w-xl flex-col rounded-2xl border border-[var(--border-strong)] bg-[var(--surface-subtle)] p-5 text-[var(--ink)] shadow-2xl">
      <header class="mb-4 flex items-center justify-between border-b border-[var(--border)] pb-3">
        <div class="flex items-center gap-3">
          <div class="flex items-center gap-2">
            <Webhook class="h-4 w-4 text-[var(--accent)]" />
            <h3 class="font-editorial text-base font-semibold text-[var(--ink-strong)]">设置</h3>
          </div>
          <div class="flex rounded-xl bg-[var(--recessed)] p-0.5 text-[11px]">
            <button
              type="button"
              class="rounded-lg px-2.5 py-1 font-medium transition"
              :class="activeTab === 'sources' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="activeTab = 'sources'; message = ''"
            >
              外部来源与接口
            </button>
            <button
              type="button"
              class="rounded-lg px-2.5 py-1 font-medium transition"
              :class="activeTab === 'general' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="activeTab = 'general'; message = ''"
            >
              常规、主题与提醒
            </button>
          </div>
        </div>
        <button
          type="button"
          class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </header>

      <div v-if="activeTab === 'sources'" class="min-h-0 flex-1 space-y-4 overflow-y-auto pr-1 text-xs">
        <!-- External Sources List -->
        <section class="space-y-2.5">
          <div class="flex items-center justify-between">
            <h4 class="font-semibold text-[var(--ink-strong)]">已配置来源（单向流入）</h4>
            <button
              type="button"
              class="flex items-center gap-1 rounded-xl bg-[var(--accent)] px-2.5 py-1 font-medium text-white transition hover:bg-[var(--accent-hover)]"
              @click="showAddForm = !showAddForm"
            >
              <Plus class="h-3.5 w-3.5" />
              <span>新增来源</span>
            </button>
          </div>

          <form
            v-if="showAddForm"
            class="space-y-2.5 rounded-xl border border-[var(--accent-border)] bg-[var(--surface)] p-3"
            @submit.prevent="handleAddSource"
          >
            <div class="grid grid-cols-2 gap-2">
              <input
                v-model="newName"
                type="text"
                required
                placeholder="来源名称（如 Outlook 日历）"
                class="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              />
              <select
                v-model="newType"
                class="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              >
                <option value="ics">通用 ICS 订阅（Outlook / Google）</option>
                <option value="http_pull">自定义 HTTP 拉取（JSON）</option>
                <option value="local_push">本机 HTTP 推送目标</option>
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
                class="flex-1 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              />
              <input
                v-model.number="newPollMinutes"
                type="number"
                min="1"
                max="1440"
                class="w-20 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-1.5 text-[var(--ink)] outline-none"
                title="轮询周期（分钟）"
              />
            </div>

            <div class="flex justify-end gap-2">
              <button
                type="button"
                class="rounded-xl px-2.5 py-1 text-[var(--ink-muted)] hover:bg-[var(--recessed)]"
                @click="showAddForm = false"
              >
                取消
              </button>
              <button
                type="submit"
                class="rounded-xl bg-[var(--accent)] px-3 py-1 font-medium text-white hover:bg-[var(--accent-hover)]"
              >
                创建
              </button>
            </div>
          </form>

          <ul class="space-y-2">
            <li
              v-for="src in sources"
              :key="src.id"
              class="rounded-xl border border-[var(--border)] bg-[var(--surface)] p-3"
            >
              <div class="flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center gap-2">
                    <span class="font-semibold text-[var(--ink-strong)]">{{ src.name }}</span>
                    <span class="rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--ink-secondary)]">
                      {{ sourceTypeLabel(src.source_type) }}
                    </span>
                    <span class="font-mono text-[10px] text-[var(--ink-muted)]">{{ src.id }}</span>
                  </div>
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
                    class="rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] p-1.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)] disabled:opacity-50"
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
          </ul>

          <p v-if="message" class="rounded-xl bg-[var(--accent-soft)] px-3 py-2 text-[var(--accent-ink)]">
            {{ message }}
          </p>
        </section>

        <!-- Local HTTP Push Server -->
        <section
          v-if="settings"
          class="space-y-2.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-3.5"
        >
          <div class="flex items-center justify-between">
            <div>
              <h4 class="font-semibold text-[var(--ink-strong)]">本机 HTTP 推送服务（127.0.0.1）</h4>
              <p class="text-[11px] text-[var(--ink-muted)]">
                允许本地脚本、自动化工具或 AI Agent 直接向本机推送待办（默认关闭）
              </p>
            </div>
            <button
              type="button"
              class="rounded-xl px-3 py-1 font-medium transition"
              :class="
                settings.local_push.enabled
                  ? 'bg-[var(--sage-soft)] text-[var(--sage-ink)]'
                  : 'bg-[var(--recessed)] text-[var(--ink-secondary)]'
              "
              @click="handleToggleLocalPush"
            >
              {{ settings.local_push.enabled ? '运行中' : '已关闭' }}
            </button>
          </div>

          <div class="space-y-1.5 pt-1 text-[11px]">
            <div class="flex items-center gap-2">
              <span class="text-[var(--ink-muted)]">地址：</span>
              <code class="rounded-md bg-[var(--recessed)] px-2 py-0.5 font-mono text-[var(--accent-ink)]">
                http://127.0.0.1:{{ settings.local_push.port }}/api/v1
              </code>
            </div>
            <div class="flex items-center gap-2">
              <span class="text-[var(--ink-muted)]">Token：</span>
              <code class="flex-1 truncate rounded-md bg-[var(--recessed)] px-2 py-0.5 font-mono text-[var(--ink-secondary)]">
                {{ settings.local_push.token }}
              </code>
              <button
                type="button"
                class="rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                @click="copyToken"
              >
                <Check v-if="copiedToken" class="inline h-3 w-3 text-[var(--sage)]" />
                <Copy v-else class="inline h-3 w-3" />
              </button>
              <button
                type="button"
                class="rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[var(--ink-secondary)] hover:bg-[var(--recessed)]"
                @click="handleRegenerateToken"
              >
                重置
              </button>
            </div>
          </div>
        </section>
      </div>

      <!-- General, Theme & Reminder Settings Tab -->
      <div
        v-else-if="settings"
        class="min-h-0 flex-1 space-y-4 overflow-y-auto pr-1 text-xs"
      >
        <section class="space-y-2.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-3.5">
          <h4 class="font-semibold text-[var(--ink-strong)]">外观主题</h4>
          <div class="grid grid-cols-3 gap-1.5 rounded-xl bg-[var(--recessed)] p-1">
            <button
              v-for="opt in THEME_OPTIONS"
              :key="opt.value"
              type="button"
              class="rounded-lg py-1.5 font-medium transition"
              :class="
                theme === opt.value
                  ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs'
                  : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
              "
              @click="emit('update:theme', opt.value)"
            >
              {{ opt.label }}
            </button>
          </div>
        </section>

        <section class="space-y-3 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-3.5">
          <h4 class="font-semibold text-[var(--ink-strong)]">桌面与启动</h4>

          <label class="flex cursor-pointer items-center justify-between">
            <span class="text-[var(--ink-secondary)]">开机自动启动</span>
            <input
              v-model="settings.general.autostart"
              type="checkbox"
              class="accent-[var(--accent)]"
            />
          </label>

          <div class="flex items-center justify-between gap-3">
            <span class="text-[var(--ink-secondary)]">切换浮起 / 嵌入桌面快捷键</span>
            <input
              v-model="settings.general.global_shortcut"
              type="text"
              placeholder="CmdOrCtrl+Shift+D"
              class="w-48 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-2.5 py-1 font-mono text-[11px] text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            />
          </div>
        </section>

        <section class="space-y-3 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-3.5">
          <h4 class="font-semibold text-[var(--ink-strong)]">默认提醒提前量（仅对定时排期生效）</h4>

          <div class="flex items-center justify-between gap-3">
            <span class="text-[var(--ink-secondary)]">新建会议默认提醒</span>
            <select
              v-model="settings.reminders.default_meeting_minutes"
              class="w-40 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-2.5 py-1 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            >
              <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
          </div>

          <div class="flex items-center justify-between gap-3">
            <span class="text-[var(--ink-secondary)]">新建任务默认提醒</span>
            <select
              v-model="settings.reminders.default_task_minutes"
              class="w-40 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-2.5 py-1 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            >
              <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
          </div>
        </section>

        <p v-if="message" class="rounded-xl bg-[var(--sage-soft)] px-3 py-2 text-[var(--sage-ink)]">
          {{ message }}
        </p>

        <div class="flex justify-end">
          <button
            type="button"
            class="rounded-xl bg-[var(--accent)] px-4 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
            @click="handleSaveGeneralSettings"
          >
            保存设置
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
