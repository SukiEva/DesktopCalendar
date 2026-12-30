<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { Check, Copy, FileText, RotateCcw, Settings, Sparkles, X } from 'lucide-vue-next';
import ToggleSwitch from '@/components/ToggleSwitch.vue';
import { copyTextToClipboard, generateAiReport, getSettings } from '@/api/tauri';
import { t } from '@/i18n';
import {
  deriveQuadrant,
  formatLocalDate,
  formatTimeHm,
  type Locale,
  type Todo,
} from '@/types/domain';

const props = defineProps<{
  open: boolean;
  todos: Todo[];
  locale: Locale;
}>();

const emit = defineEmits<{
  close: [];
  openAiSettings: [];
}>();

const period = ref<'daily' | 'weekly'>('daily');
const includeMeetings = ref(true);
const includePending = ref(true);
const content = ref('');
const aiGenerated = ref(false);
const generatingAi = ref(false);
const aiConfigured = ref(false);
const aiError = ref('');
const copied = ref(false);

function getDateRange(p: 'daily' | 'weekly'): { startStr: string; endStr: string; startTs: number; endTs: number } {
  const now = new Date();
  if (p === 'daily') {
    const start = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0);
    const end = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 23, 59, 59);
    const d = formatLocalDate(start);
    return {
      startStr: d,
      endStr: d,
      startTs: Math.floor(start.getTime() / 1000),
      endTs: Math.floor(end.getTime() / 1000),
    };
  }
  const mondayOffset = (now.getDay() + 6) % 7;
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - mondayOffset, 0, 0, 0);
  const end = new Date(start.getFullYear(), start.getMonth(), start.getDate() + 6, 23, 59, 59);
  return {
    startStr: formatLocalDate(start),
    endStr: formatLocalDate(end),
    startTs: Math.floor(start.getTime() / 1000),
    endTs: Math.floor(end.getTime() / 1000),
  };
}

function todoInRange(todo: Todo, range: ReturnType<typeof getDateRange>): boolean {
  if (todo.completed_at !== null && todo.completed_at >= range.startTs && todo.completed_at <= range.endTs) {
    return true;
  }
  if (todo.schedule.kind === 'all_day') {
    return todo.schedule.end_date >= range.startStr && todo.schedule.start_date <= range.endStr;
  }
  if (todo.schedule.kind === 'timed') {
    return todo.schedule.start_at >= range.startTs && todo.schedule.start_at <= range.endTs;
  }
  return false;
}

function formatItemLine(todo: Todo, showDate: boolean): string {
  const quad = deriveQuadrant(todo);
  let timeHint = '';
  if (todo.schedule.kind === 'timed') {
    const dt = new Date(todo.schedule.start_at * 1000);
    const datePart = showDate ? `${dt.getMonth() + 1}/${dt.getDate()} ` : '';
    const hm = formatTimeHm(todo.schedule.start_at);
    const endHm = todo.schedule.end_at !== null ? `-${formatTimeHm(todo.schedule.end_at)}` : '';
    timeHint = ` (${datePart}${hm}${endHm})`;
  } else if (todo.schedule.kind === 'all_day' && showDate) {
    timeHint = ` (${todo.schedule.start_date})`;
  }
  const notePart = todo.notes.trim() ? ` — ${todo.notes.trim().split('\n')[0]}` : '';
  return `- [${quad}] ${todo.title}${timeHint}${notePart}`;
}

const rawMarkdown = computed(() => {
  if (!props.open) return '';
  const range = getDateRange(period.value);
  const isEn = props.locale === 'en-US';
  const isWeekly = period.value === 'weekly';
  const inRange = props.todos.filter((item) => todoInRange(item, range));

  const completedTasks = inRange.filter(
    (item) => item.kind === 'task' && item.completed_at !== null,
  );
  const meetings = includeMeetings.value
    ? inRange
        .filter((item) => item.kind === 'meeting')
        .sort((a, b) => {
          const sa = a.schedule.kind === 'timed' ? a.schedule.start_at : 0;
          const sb = b.schedule.kind === 'timed' ? b.schedule.start_at : 0;
          return sa - sb;
        })
    : [];
  const pendingTasks = includePending.value
    ? inRange.filter((item) => item.kind === 'task' && item.completed_at === null)
    : [];

  const title = isWeekly
    ? isEn
      ? `# Weekly Report (${range.startStr} ~ ${range.endStr})`
      : `# 周报（${range.startStr} ~ ${range.endStr}）`
    : isEn
      ? `# Daily Report (${range.startStr})`
      : `# 日报（${range.startStr}）`;

  const sections: string[] = [title, ''];

  sections.push(isEn ? '## Completed Tasks' : '## 已完成事项');
  if (completedTasks.length === 0) {
    sections.push(isEn ? '- (None)' : '- （暂无）');
  } else {
    for (const item of completedTasks) {
      sections.push(formatItemLine(item, isWeekly));
    }
  }
  sections.push('');

  if (includeMeetings.value) {
    sections.push(isEn ? '## Meetings & Syncs' : '## 会议与沟通');
    if (meetings.length === 0) {
      sections.push(isEn ? '- (None)' : '- （暂无）');
    } else {
      for (const item of meetings) {
        sections.push(formatItemLine(item, isWeekly));
      }
    }
    sections.push('');
  }

  if (includePending.value) {
    sections.push(isEn ? '## In Progress / Next Steps' : '## 进行中 / 后续跟进');
    if (pendingTasks.length === 0) {
      sections.push(isEn ? '- (None)' : '- （暂无）');
    } else {
      for (const item of pendingTasks) {
        sections.push(formatItemLine(item, isWeekly));
      }
    }
    sections.push('');
  }

  return sections.join('\n').trim();
});

watch(
  [() => props.open, period, includeMeetings, includePending],
  async ([isOpen]) => {
    if (!isOpen) return;
    aiError.value = '';
    aiGenerated.value = false;
    content.value = rawMarkdown.value;
    try {
      const cfg = await getSettings();
      aiConfigured.value = Boolean(cfg.ai?.base_url?.trim() && cfg.ai?.model?.trim());
    } catch {
      aiConfigured.value = false;
    }
  },
  { immediate: true },
);

async function handleGenerateAi() {
  if (generatingAi.value) return;
  aiError.value = '';
  generatingAi.value = true;
  try {
    const result = await generateAiReport(period.value, rawMarkdown.value, props.locale);
    content.value = result;
    aiGenerated.value = true;
  } catch (err) {
    const msg =
      typeof err === 'object' && err !== null && 'message' in err
        ? String((err as { message: unknown }).message)
        : String(err);
    aiError.value = msg;
  } finally {
    generatingAi.value = false;
  }
}

function handleRestoreRaw() {
  content.value = rawMarkdown.value;
  aiGenerated.value = false;
  aiError.value = '';
}

async function handleCopy() {
  await copyTextToClipboard(content.value);
  copied.value = true;
  window.setTimeout(() => {
    copied.value = false;
  }, 1800);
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
      <div
        class="modal-panel flex h-[520px] max-h-[88vh] w-[620px] max-w-[94vw] flex-col overflow-hidden rounded-2xl border border-[var(--border-strong)] bg-[var(--surface)] text-[var(--ink)] shadow-2xl"
      >
      <header class="flex shrink-0 items-center justify-between border-b border-[var(--border)] px-5 py-3.5">
        <div class="flex items-center gap-2">
          <div class="flex h-7 w-7 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent)]">
            <FileText class="h-4 w-4" />
          </div>
          <div>
            <h3 class="font-editorial text-sm font-semibold text-[var(--ink-strong)]">
              {{ t('report.title') }}
            </h3>
            <p class="text-[11px] text-[var(--ink-muted)]">{{ t('report.subtitle') }}</p>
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

      <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-[var(--border)] bg-[var(--surface-subtle)] px-5 py-2.5 text-xs">
        <div class="flex rounded-xl bg-[var(--recessed)] p-0.5 text-[11px]">
          <button
            type="button"
            class="rounded-lg px-3 py-1 font-medium transition"
            :class="
              period === 'daily'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            @click="period = 'daily'"
          >
            {{ t('report.daily') }}
          </button>
          <button
            type="button"
            class="rounded-lg px-3 py-1 font-medium transition"
            :class="
              period === 'weekly'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            @click="period = 'weekly'"
          >
            {{ t('report.weekly') }}
          </button>
        </div>

        <div class="flex items-center gap-4 text-[11px] text-[var(--ink-secondary)]">
          <label
            class="flex cursor-pointer items-center gap-1.5 select-none"
            @click="includeMeetings = !includeMeetings"
          >
            <span>{{ t('report.includeMeetings') }}</span>
            <ToggleSwitch
              :model-value="includeMeetings"
              size="sm"
              :aria-label="t('report.includeMeetings')"
              @click.stop
              @update:model-value="includeMeetings = $event"
            />
          </label>
          <label
            class="flex cursor-pointer items-center gap-1.5 select-none"
            @click="includePending = !includePending"
          >
            <span>{{ t('report.includePending') }}</span>
            <ToggleSwitch
              :model-value="includePending"
              size="sm"
              :aria-label="t('report.includePending')"
              @click.stop
              @update:model-value="includePending = $event"
            />
          </label>
        </div>
      </div>

      <div class="flex min-h-0 flex-1 flex-col gap-2 p-4">
        <div
          v-if="aiError"
          class="flex items-center justify-between gap-2 rounded-xl border border-[#C5503B]/30 bg-[#C5503B]/10 px-3 py-2 text-[11px] text-[#C5503B]"
        >
          <span class="min-w-0 flex-1 break-words">{{ aiError }}</span>
          <button
            v-if="!aiConfigured"
            type="button"
            class="shrink-0 rounded-lg bg-[#C5503B] px-2 py-0.5 text-[10px] font-medium text-white hover:opacity-90"
            @click="emit('openAiSettings')"
          >
            {{ t('report.configureAi') }}
          </button>
        </div>

        <textarea
          v-model="content"
          class="min-h-0 flex-1 resize-none rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-3 font-mono text-xs leading-relaxed text-[var(--ink)] outline-none transition focus:border-[var(--accent)] focus:bg-[var(--surface)]"
        />
      </div>

      <footer class="flex shrink-0 items-center justify-between gap-2 border-t border-[var(--border)] px-5 py-3 text-xs">
        <div class="flex items-center gap-2">
          <button
            v-if="aiConfigured"
            type="button"
            :disabled="generatingAi"
            class="flex items-center gap-1.5 rounded-xl border border-[var(--accent-border)] bg-[var(--accent-soft)] px-3 py-1.5 font-medium text-[var(--accent-ink)] transition hover:opacity-90 disabled:opacity-50"
            @click="handleGenerateAi"
          >
            <Sparkles class="h-3.5 w-3.5" :class="generatingAi ? 'animate-pulse' : ''" />
            <span>{{ generatingAi ? t('report.aiGenerating') : t('report.aiPolish') }}</span>
          </button>
          <button
            v-else
            type="button"
            class="flex items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-3 py-1.5 font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
            @click="emit('openAiSettings')"
          >
            <Settings class="h-3.5 w-3.5" />
            <span>{{ t('report.configureAiHint') }}</span>
          </button>

          <button
            v-if="aiGenerated"
            type="button"
            class="flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
            @click="handleRestoreRaw"
          >
            <RotateCcw class="h-3 w-3" />
            <span>{{ t('report.restoreRaw') }}</span>
          </button>
        </div>

        <button
          type="button"
          class="flex items-center gap-1.5 rounded-xl bg-[var(--accent)] px-3.5 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
          @click="handleCopy"
        >
          <Check v-if="copied" class="h-3.5 w-3.5" />
          <Copy v-else class="h-3.5 w-3.5" />
          <span>{{ copied ? t('report.copied') : t('report.copyMarkdown') }}</span>
        </button>
      </footer>
    </div>
  </div>
  </Transition>
</template>
