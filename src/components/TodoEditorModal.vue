<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { Bell, Calendar, ExternalLink, Link2, Trash2, Video, X } from 'lucide-vue-next';
import InfoTooltip from '@/components/InfoTooltip.vue';
import { openExternalUrl } from '@/api/tauri';
import {
  formatLocalDate,
  type CreateTodoInput,
  type RemindMinutes,
  type Schedule,
  type Todo,
  type TodoKind,
  type UpdateTodoInput,
} from '@/types/domain';

export type TodoModalState =
  | { mode: 'create'; draft: Partial<CreateTodoInput> }
  | { mode: 'edit'; todo: Todo }
  | null;

const props = defineProps<{
  state: TodoModalState;
}>();

const emit = defineEmits<{
  close: [];
  create: [input: CreateTodoInput];
  save: [input: UpdateTodoInput];
  delete: [id: string];
}>();

const titleInputRef = ref<HTMLInputElement | null>(null);
const title = ref('');
const notes = ref('');
const link = ref('');
const kind = ref<TodoKind>('task');
const important = ref(false);
const urgent = ref(false);
const scheduleKind = ref<'none' | 'all_day' | 'timed'>('none');
const startDate = ref('');
const endDate = ref('');
const startDateTime = ref('');
const endDateTime = ref('');
const remindBefore = ref<RemindMinutes | null>(null);
const errorMsg = ref('');

const REMIND_OPTIONS: Array<{ value: RemindMinutes | null; label: string }> = [
  { value: null, label: '不提醒' },
  { value: 0, label: '准时' },
  { value: 5, label: '提前 5 分钟' },
  { value: 10, label: '提前 10 分钟' },
  { value: 15, label: '提前 15 分钟' },
  { value: 30, label: '提前 30 分钟' },
  { value: 60, label: '提前 1 小时' },
];

function unixToLocalInput(unixSec: number): string {
  const d = new Date(unixSec * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function defaultTimedRange(): [string, string] {
  const start = new Date();
  start.setMinutes(0, 0, 0);
  start.setHours(start.getHours() + 1);
  const end = new Date(start.getTime() + 60 * 60 * 1000);
  return [
    unixToLocalInput(Math.floor(start.getTime() / 1000)),
    unixToLocalInput(Math.floor(end.getTime() / 1000)),
  ];
}

watch(
  () => props.state,
  async (st) => {
    errorMsg.value = '';
    if (!st) return;

    const todayStr = formatLocalDate(new Date());
    const [defStart, defEnd] = defaultTimedRange();

    if (st.mode === 'edit') {
      const t = st.todo;
      title.value = t.title;
      notes.value = t.notes;
      link.value = t.link ?? '';
      kind.value = t.kind;
      important.value = t.important;
      urgent.value = t.urgent;
      remindBefore.value = t.remind_before_minutes;
      applyScheduleToFields(t.schedule, todayStr, defStart, defEnd);
    } else {
      const d = st.draft;
      title.value = d.title ?? '';
      notes.value = d.notes ?? '';
      link.value = d.link ?? '';
      kind.value = d.kind ?? 'task';
      important.value = d.important ?? false;
      urgent.value = d.urgent ?? false;
      const sched: Schedule = d.schedule ?? { kind: 'none' };
      remindBefore.value =
        d.remind_before_minutes !== undefined
          ? d.remind_before_minutes
          : sched.kind === 'timed' && kind.value === 'meeting'
            ? 10
            : null;
      applyScheduleToFields(sched, todayStr, defStart, defEnd);
    }

    await nextTick();
    titleInputRef.value?.focus();
  },
  { immediate: true },
);

function applyScheduleToFields(
  sched: Schedule,
  todayStr: string,
  defStart: string,
  defEnd: string,
) {
  scheduleKind.value = sched.kind;
  if (sched.kind === 'all_day') {
    startDate.value = sched.start_date;
    endDate.value = sched.end_date;
    startDateTime.value = defStart;
    endDateTime.value = defEnd;
  } else if (sched.kind === 'timed') {
    startDate.value = todayStr;
    endDate.value = todayStr;
    startDateTime.value = unixToLocalInput(sched.start_at);
    endDateTime.value = sched.end_at ? unixToLocalInput(sched.end_at) : '';
  } else {
    startDate.value = todayStr;
    endDate.value = todayStr;
    startDateTime.value = defStart;
    endDateTime.value = defEnd;
  }
}

watch(kind, (nextKind) => {
  if (nextKind === 'meeting') {
    scheduleKind.value = 'timed';
    if (!startDateTime.value || !endDateTime.value) {
      const [s, e] = defaultTimedRange();
      if (!startDateTime.value) startDateTime.value = s;
      if (!endDateTime.value) endDateTime.value = e;
    }
    if (props.state?.mode === 'create' && remindBefore.value === null) {
      remindBefore.value = 10;
    }
  }
});

const isEditMode = computed(() => props.state?.mode === 'edit');
const isFromExternal = computed(
  () => props.state?.mode === 'edit' && Boolean(props.state.todo.source_id),
);

function handleSubmit() {
  const st = props.state;
  if (!st) return;
  errorMsg.value = '';

  const trimmedTitle = title.value.trim();
  if (!trimmedTitle) {
    errorMsg.value = '标题不能为空';
    return;
  }

  let schedule: Schedule = { kind: 'none' };
  if (scheduleKind.value === 'all_day') {
    if (!startDate.value || !endDate.value || endDate.value < startDate.value) {
      errorMsg.value = '结束日期不能早于开始日期';
      return;
    }
    schedule = { kind: 'all_day', start_date: startDate.value, end_date: endDate.value };
  } else if (scheduleKind.value === 'timed') {
    const startMs = Date.parse(startDateTime.value);
    if (Number.isNaN(startMs)) {
      errorMsg.value = '请填写有效的开始时间';
      return;
    }
    const startSec = Math.floor(startMs / 1000);
    let endSec: number | null = null;
    if (endDateTime.value) {
      const endMs = Date.parse(endDateTime.value);
      if (Number.isNaN(endMs)) {
        errorMsg.value = '请填写有效的结束时间';
        return;
      }
      endSec = Math.floor(endMs / 1000);
      if (endSec <= startSec) {
        errorMsg.value = '结束时间必须晚于开始时间';
        return;
      }
    }
    if (kind.value === 'meeting' && endSec === null) {
      errorMsg.value = '会议必须设置结束时间（用于结束后自动完成）';
      return;
    }
    schedule = { kind: 'timed', start_at: startSec, end_at: endSec };
  } else if (kind.value === 'meeting') {
    errorMsg.value = '会议必须选择定时排期';
    return;
  }

  const trimmedLink = link.value.trim();
  if (trimmedLink && !/^https?:\/\//i.test(trimmedLink)) {
    errorMsg.value = '链接需以 http:// 或 https:// 开头';
    return;
  }

  const remindVal = schedule.kind === 'timed' ? remindBefore.value : null;

  if (st.mode === 'create') {
    emit('create', {
      title: trimmedTitle,
      notes: notes.value,
      link: trimmedLink,
      kind: kind.value,
      important: important.value,
      urgent: urgent.value,
      schedule,
      remind_before_minutes: remindVal,
    });
  } else {
    emit('save', {
      id: st.todo.id,
      title: trimmedTitle,
      notes: notes.value,
      link: trimmedLink,
      kind: kind.value,
      important: important.value,
      urgent: urgent.value,
      schedule,
      remind_before_minutes: remindVal,
    });
  }
}

function handleKeydown(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
    e.preventDefault();
    handleSubmit();
  } else if (e.key === 'Escape') {
    emit('close');
  }
}
</script>

<template>
  <div
    v-if="state"
    class="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-xs"
    :style="{ backgroundColor: 'var(--overlay-bg)' }"
    @click.self="emit('close')"
    @keydown="handleKeydown"
  >
    <div class="w-full max-w-md rounded-2xl border border-[var(--border-strong)] bg-[var(--surface-subtle)] p-5 text-[var(--ink)] shadow-2xl">
      <header class="mb-4 flex items-center justify-between border-b border-[var(--border)] pb-3">
        <div class="flex items-center gap-2">
          <Video v-if="kind === 'meeting'" class="h-4 w-4 text-[var(--accent)]" />
          <Calendar v-else class="h-4 w-4 text-[var(--sage)]" />
          <h3 class="font-editorial text-base font-semibold text-[var(--ink-strong)]">
            {{ isEditMode ? '编辑待办' : '新建待办' }}
          </h3>
          <span
            v-if="isFromExternal"
            class="rounded-md bg-[var(--accent-soft)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-ink)]"
          >
            外部来源同步
          </span>
        </div>
        <button
          type="button"
          class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </header>

      <form class="space-y-3.5 text-xs" @submit.prevent="handleSubmit">
        <div>
          <label class="mb-1 block font-medium text-[var(--ink-secondary)]">标题</label>
          <input
            ref="titleInputRef"
            v-model="title"
            type="text"
            placeholder="准备做什么？"
            class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-2 text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none focus:border-[var(--accent)]"
          />
        </div>

        <div class="grid grid-cols-2 gap-2.5">
          <div>
            <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
              <span>类型</span>
              <InfoTooltip text="任务需手动勾选完成；会议必须设置起止时间，结束时间过后会自动勾选完成（可手动撤销，不会重复勾回）。" />
            </label>
            <div class="flex rounded-xl bg-[var(--recessed)] p-0.5">
              <button
                type="button"
                class="flex-1 rounded-lg py-1 font-medium transition"
                :class="kind === 'task' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
                @click="kind = 'task'"
              >
                任务
              </button>
              <button
                type="button"
                class="flex-1 rounded-lg py-1 font-medium transition"
                :class="kind === 'meeting' ? 'bg-[var(--surface)] text-[var(--accent-ink)] shadow-xs' : 'text-[var(--ink-muted)]'"
                @click="kind = 'meeting'"
              >
                会议
              </button>
            </div>
          </div>

          <div>
            <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
              <span>四象限</span>
              <InfoTooltip
                align="right"
                text="由「重要」与「紧急」两个开关组合决定待办所在的四象限，不会随排期自动变化。"
              />
            </label>
            <div class="flex gap-1.5">
              <button
                type="button"
                class="flex-1 rounded-xl border py-1 font-medium transition"
                :class="
                  important
                    ? 'border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                    : 'border-[var(--border)] bg-[var(--surface)] text-[var(--ink-muted)]'
                "
                @click="important = !important"
              >
                重要
              </button>
              <button
                type="button"
                class="flex-1 rounded-xl border py-1 font-medium transition"
                :class="
                  urgent
                    ? 'border-[var(--ochre)] bg-[var(--ochre-soft)] text-[var(--ochre-ink)]'
                    : 'border-[var(--border)] bg-[var(--surface)] text-[var(--ink-muted)]'
                "
                @click="urgent = !urgent"
              >
                紧急
              </button>
            </div>
          </div>
        </div>

        <div>
          <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
            <span>排期</span>
            <InfoTooltip text="无排期只显示在四象限和列表；全天按纯日期展示在日历；定时支持精确时间段与系统提醒。" />
          </label>
          <div class="flex rounded-xl bg-[var(--recessed)] p-0.5">
            <button
              type="button"
              :disabled="kind === 'meeting'"
              class="flex-1 rounded-lg py-1 font-medium transition disabled:opacity-40"
              :class="scheduleKind === 'none' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="scheduleKind = 'none'"
            >
              无排期
            </button>
            <button
              type="button"
              :disabled="kind === 'meeting'"
              class="flex-1 rounded-lg py-1 font-medium transition disabled:opacity-40"
              :class="scheduleKind === 'all_day' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="scheduleKind = 'all_day'"
            >
              全天
            </button>
            <button
              type="button"
              class="flex-1 rounded-lg py-1 font-medium transition"
              :class="scheduleKind === 'timed' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="scheduleKind = 'timed'"
            >
              定时
            </button>
          </div>
        </div>

        <div v-if="scheduleKind === 'all_day'" class="grid grid-cols-2 gap-2.5">
          <div>
            <label class="mb-1 block font-medium text-[var(--ink-secondary)]">开始日期</label>
            <input
              v-model="startDate"
              type="date"
              class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            />
          </div>
          <div>
            <label class="mb-1 block font-medium text-[var(--ink-secondary)]">结束日期</label>
            <input
              v-model="endDate"
              type="date"
              class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            />
          </div>
        </div>

        <div v-if="scheduleKind === 'timed'" class="space-y-2.5">
          <div class="grid grid-cols-2 gap-2.5">
            <div>
              <label class="mb-1 block font-medium text-[var(--ink-secondary)]">开始时间</label>
              <input
                v-model="startDateTime"
                type="datetime-local"
                class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              />
            </div>
            <div>
              <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
                <span>结束时间</span>
                <span v-if="kind === 'meeting'" class="text-[var(--accent)]">*</span>
              </label>
              <input
                v-model="endDateTime"
                type="datetime-local"
                class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              />
            </div>
          </div>

          <div class="flex items-center gap-2">
            <Bell class="h-3.5 w-3.5 text-[var(--ink-muted)]" />
            <span class="font-medium text-[var(--ink-secondary)]">提醒</span>
            <select
              v-model="remindBefore"
              class="flex-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            >
              <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
          </div>
        </div>

        <div>
          <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
            <span>链接</span>
            <InfoTooltip text="选填会议或文档链接（http:// 或 https://），保存后可在日历、四象限和列表直接点击打开。" />
          </label>
          <div class="flex gap-1.5">
            <div class="relative flex-1">
              <Link2 class="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--ink-muted)]" />
              <input
                v-model="link"
                type="url"
                placeholder="https://..."
                class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] py-1.5 pr-3 pl-8 text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none focus:border-[var(--accent)]"
              />
            </div>
            <button
              v-if="link.trim()"
              type="button"
              class="flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 font-medium text-[var(--accent-ink)] transition hover:bg-[var(--accent-soft)]"
              title="在浏览器中打开链接"
              @click="openExternalUrl(link)"
            >
              <ExternalLink class="h-3.5 w-3.5" />
              <span>打开</span>
            </button>
          </div>
        </div>

        <div>
          <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
            <span>备注</span>
            <InfoTooltip text="纯文本备注仅保留在本地，即使该待办来自外部同步也不会被下次同步覆盖。" />
          </label>
          <textarea
            v-model="notes"
            rows="3"
            placeholder="纯文本备注..."
            class="w-full resize-none rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-2 text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none focus:border-[var(--accent)]"
          />
        </div>

        <p v-if="errorMsg" class="rounded-xl bg-[#C5503B]/15 px-3 py-2 text-[#C5503B]">
          {{ errorMsg }}
        </p>

        <footer class="flex items-center justify-between border-t border-[var(--border)] pt-3.5">
          <button
            v-if="state.mode === 'edit'"
            type="button"
            class="flex items-center gap-1 rounded-xl px-2.5 py-1.5 font-medium text-[#C5503B] transition hover:bg-[#C5503B]/10"
            @click="emit('delete', state.todo.id)"
          >
            <Trash2 class="h-3.5 w-3.5" />
            <span>删除</span>
          </button>
          <span v-else class="text-[10px] text-[var(--ink-muted)]">⌘/Ctrl + Enter 快捷创建</span>

          <div class="flex gap-2">
            <button
              type="button"
              class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 py-1.5 font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)]"
              @click="emit('close')"
            >
              取消
            </button>
            <button
              type="submit"
              class="rounded-xl bg-[var(--accent)] px-4 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
            >
              {{ isEditMode ? '保存' : '创建' }}
            </button>
          </div>
        </footer>
      </form>
    </div>
  </div>
</template>
