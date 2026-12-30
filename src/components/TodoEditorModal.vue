<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { Bell, Calendar, Check, ExternalLink, Link2, Plus, Repeat, Trash2, Video, X } from 'lucide-vue-next';
import InfoTooltip from '@/components/InfoTooltip.vue';
import { openExternalUrl } from '@/api/tauri';
import { t } from '@/i18n';
import { buildChildrenMap, buildParentOptions } from '@/utils/todoTree';
import {
  formatLocalDate,
  getTodoLinks,
  type CreateTodoInput,
  type RecurrenceFreq,
  type RecurrenceRule,
  type RemindMinutes,
  type Schedule,
  type Todo,
  type TodoKind,
  type TodoLink,
  type UpdateTodoInput,
} from '@/types/domain';

export type TodoModalState =
  | { mode: 'create'; draft: Partial<CreateTodoInput> }
  | { mode: 'edit'; todo: Todo }
  | null;

const props = defineProps<{
  state: TodoModalState;
  todos: Todo[];
}>();

const emit = defineEmits<{
  close: [];
  create: [input: CreateTodoInput];
  save: [input: UpdateTodoInput];
  delete: [id: string];
  openCreateSubtask: [draft: Partial<CreateTodoInput>];
  editTodo: [todo: Todo];
  toggleComplete: [id: string, completed: boolean];
}>();

const titleInputRef = ref<HTMLInputElement | null>(null);
const parentId = ref<string | null>(null);
const title = ref('');
const notes = ref('');
const links = ref<TodoLink[]>([{ label: '', url: '', is_primary: true }]);
const kind = ref<TodoKind>('task');
const important = ref(false);
const urgent = ref(false);
const scheduleKind = ref<'none' | 'all_day' | 'timed'>('none');
const startDate = ref('');
const endDate = ref('');
const startDateTime = ref('');
const endDateTime = ref('');
const remindBefore = ref<RemindMinutes | null>(null);
const recurrenceFreq = ref<'none' | RecurrenceFreq>('none');
const recurrenceInterval = ref<number>(1);
const recurrenceWeekdays = ref<number[]>([]);
const recurrenceUntil = ref<string>('');
const errorMsg = ref('');

const WEEKDAY_OPTIONS = computed(() => [
  { value: 1, label: t('calendar.w0') },
  { value: 2, label: t('calendar.w1') },
  { value: 3, label: t('calendar.w2') },
  { value: 4, label: t('calendar.w3') },
  { value: 5, label: t('calendar.w4') },
  { value: 6, label: t('calendar.w5') },
  { value: 7, label: t('calendar.w6') },
]);

function toggleRecurrenceWeekday(wd: number) {
  if (recurrenceWeekdays.value.includes(wd)) {
    recurrenceWeekdays.value = recurrenceWeekdays.value.filter((d) => d !== wd);
  } else {
    recurrenceWeekdays.value = [...recurrenceWeekdays.value, wd].sort((a, b) => a - b);
  }
}

function applyRecurrenceToFields(rule: RecurrenceRule | null | undefined) {
  if (!rule) {
    recurrenceFreq.value = 'none';
    recurrenceInterval.value = 1;
    recurrenceWeekdays.value = [];
    recurrenceUntil.value = '';
    return;
  }
  recurrenceFreq.value = rule.freq;
  recurrenceInterval.value = Math.max(1, rule.interval || 1);
  recurrenceWeekdays.value = [...(rule.weekdays ?? [])];
  recurrenceUntil.value = rule.until_date ?? '';
}

const REMIND_OPTIONS = computed<Array<{ value: RemindMinutes | null; label: string }>>(() => [
  { value: null, label: t('editor.remindNone') },
  { value: 0, label: t('editor.remind0') },
  { value: 5, label: t('editor.remind5') },
  { value: 10, label: t('editor.remind10') },
  { value: 15, label: t('editor.remind15') },
  { value: 30, label: t('editor.remind30') },
  { value: 60, label: t('editor.remind60') },
]);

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
      parentId.value = t.parent_id ?? null;
      title.value = t.title;
      notes.value = t.notes;
      const existingLinks = getTodoLinks(t);
      links.value =
        existingLinks.length > 0
          ? existingLinks.map((l, i) => ({
              label: l.label ?? '',
              url: l.url ?? '',
              is_primary: l.is_primary ?? i === 0,
            }))
          : [{ label: '', url: '', is_primary: true }];
      kind.value = t.kind;
      important.value = t.important;
      urgent.value = t.urgent;
      remindBefore.value = t.remind_before_minutes;
      applyScheduleToFields(t.schedule, todayStr, defStart, defEnd);
      applyRecurrenceToFields(t.recurrence);
    } else {
      const d = st.draft;
      parentId.value = d.parent_id ?? null;
      title.value = d.title ?? '';
      notes.value = d.notes ?? '';
      const draftLinks =
        d.links && d.links.length > 0
          ? d.links.map((l, i) => ({
              label: l.label ?? '',
              url: l.url ?? '',
              is_primary: l.is_primary ?? i === 0,
            }))
          : d.link?.trim()
            ? [{ label: '', url: d.link.trim(), is_primary: true }]
            : [{ label: '', url: '', is_primary: true }];
      links.value = draftLinks;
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
      applyRecurrenceToFields(d.recurrence);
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
const parentOptions = computed(() => {
  if (!props.state) return [];
  return buildParentOptions(
    props.todos,
    props.state.mode === 'edit' ? props.state.todo.id : null,
  );
});
const directSubtasks = computed(() => {
  if (props.state?.mode !== 'edit') return [];
  return buildChildrenMap(props.todos).get(props.state.todo.id) ?? [];
});

function handleAddChildSubtask() {
  if (props.state?.mode !== 'edit') return;
  const parent = props.state.todo;
  emit('openCreateSubtask', {
    parent_id: parent.id,
    kind: 'task',
    important: parent.important,
    urgent: parent.urgent,
    schedule: { kind: 'none' },
  });
}

function handleSubmit() {
  const st = props.state;
  if (!st) return;
  errorMsg.value = '';

  const trimmedTitle = title.value.trim();
  if (!trimmedTitle) {
    errorMsg.value = t('editor.errTitle');
    return;
  }

  let schedule: Schedule = { kind: 'none' };
  if (scheduleKind.value === 'all_day') {
    if (!startDate.value || !endDate.value || endDate.value < startDate.value) {
      errorMsg.value = t('editor.errEndDate');
      return;
    }
    schedule = { kind: 'all_day', start_date: startDate.value, end_date: endDate.value };
  } else if (scheduleKind.value === 'timed') {
    const startMs = Date.parse(startDateTime.value);
    if (Number.isNaN(startMs)) {
      errorMsg.value = t('editor.errStartTime');
      return;
    }
    const startSec = Math.floor(startMs / 1000);
    let endSec: number | null = null;
    if (endDateTime.value) {
      const endMs = Date.parse(endDateTime.value);
      if (Number.isNaN(endMs)) {
        errorMsg.value = t('editor.errEndAfterStart');
        return;
      }
      endSec = Math.floor(endMs / 1000);
      if (endSec <= startSec) {
        errorMsg.value = t('editor.errEndAfterStart');
        return;
      }
    }
    if (kind.value === 'meeting' && endSec === null) {
      errorMsg.value = t('editor.errMeetingEnd');
      return;
    }
    schedule = { kind: 'timed', start_at: startSec, end_at: endSec };
  } else if (kind.value === 'meeting') {
    errorMsg.value = t('editor.errMeetingEnd');
    return;
  }

  const cleanedLinks: TodoLink[] = [];
  for (const item of links.value) {
    const trimmedUrl = item.url.trim();
    if (!trimmedUrl) continue;
    if (!/^https?:\/\//i.test(trimmedUrl)) {
      errorMsg.value = t('editor.errLink');
      return;
    }
    cleanedLinks.push({
      label: item.label.trim(),
      url: trimmedUrl,
      is_primary: Boolean(item.is_primary),
    });
  }
  const primaryIdx = Math.max(0, cleanedLinks.findIndex((l) => l.is_primary));
  cleanedLinks.forEach((l, i) => {
    l.is_primary = i === primaryIdx;
  });
  const primaryLink = cleanedLinks[primaryIdx]?.url ?? '';

  const remindVal = schedule.kind === 'timed' ? remindBefore.value : null;
  const recurrenceVal: RecurrenceRule | null =
    schedule.kind !== 'none' && recurrenceFreq.value !== 'none'
      ? {
          freq: recurrenceFreq.value,
          interval: Math.min(365, Math.max(1, Math.floor(Number(recurrenceInterval.value) || 1))),
          weekdays: recurrenceFreq.value === 'weekly' ? [...recurrenceWeekdays.value] : [],
          until_date: recurrenceUntil.value.trim() ? recurrenceUntil.value.trim() : null,
        }
      : null;

  if (st.mode === 'create') {
    emit('create', {
      parent_id: parentId.value,
      title: trimmedTitle,
      notes: notes.value,
      link: primaryLink,
      links: cleanedLinks,
      kind: kind.value,
      important: important.value,
      urgent: urgent.value,
      schedule,
      recurrence: recurrenceVal,
      remind_before_minutes: remindVal,
    });
  } else {
    emit('save', {
      id: st.todo.id,
      parent_id: parentId.value,
      title: trimmedTitle,
      notes: notes.value,
      link: primaryLink,
      links: cleanedLinks,
      kind: kind.value,
      important: important.value,
      urgent: urgent.value,
      schedule,
      recurrence: recurrenceVal,
      remind_before_minutes: remindVal,
    });
  }
}

function addLinkRow() {
  links.value.push({ label: '', url: '', is_primary: links.value.length === 0 });
}

function setPrimaryLinkRow(index: number) {
  links.value.forEach((item, idx) => {
    item.is_primary = idx === index;
  });
}

function removeLinkRow(index: number) {
  if (links.value.length <= 1) {
    links.value = [{ label: '', url: '', is_primary: true }];
    return;
  }
  const wasPrimary = Boolean(links.value[index]?.is_primary);
  links.value.splice(index, 1);
  if (wasPrimary && links.value.length > 0) {
    links.value[0].is_primary = true;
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
  <Transition name="modal-fade">
    <div
      v-if="state"
      class="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-xs"
      :style="{ backgroundColor: 'var(--overlay-bg)' }"
      @click.self="emit('close')"
      @keydown="handleKeydown"
    >
      <div class="modal-panel max-h-[90vh] w-full max-w-md overflow-y-auto rounded-2xl border border-[var(--border-strong)] bg-[var(--surface-subtle)] p-5 text-[var(--ink)] shadow-2xl">
      <header class="mb-4 flex items-center justify-between border-b border-[var(--border)] pb-3">
        <div class="flex items-center gap-2">
          <Video v-if="kind === 'meeting'" class="h-4 w-4 text-[var(--accent)]" />
          <Calendar v-else class="h-4 w-4 text-[var(--sage)]" />
          <h3 class="font-editorial text-base font-semibold text-[var(--ink-strong)]">
            {{ isEditMode ? t('editor.editTitle') : t('editor.createTitle') }}
          </h3>
          <span
            v-if="isFromExternal"
            class="rounded-md bg-[var(--accent-soft)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-ink)]"
          >
            {{ t('editor.externalBadge') }}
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
          <label class="mb-1 block font-medium text-[var(--ink-secondary)]">{{ t('editor.titleLabel') }}</label>
          <input
            ref="titleInputRef"
            v-model="title"
            type="text"
            :placeholder="t('editor.titlePlaceholder')"
            class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-2 text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none focus:border-[var(--accent)]"
          />
        </div>

        <div>
          <label class="mb-1 block font-medium text-[var(--ink-secondary)]">{{ t('editor.parentLabel') }}</label>
          <select
            v-model="parentId"
            class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
          >
            <option :value="null">{{ t('editor.parentNone') }}</option>
            <option v-for="opt in parentOptions" :key="opt.id" :value="opt.id">
              {{ `${'— '.repeat(opt.depth)}${opt.title}` }}
            </option>
          </select>
        </div>

        <div class="grid grid-cols-2 gap-2.5">
          <div>
            <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
              <span>{{ t('editor.kind') }}</span>
              <InfoTooltip :text="t('editor.meetingTip')" />
            </label>
            <div class="flex rounded-xl bg-[var(--recessed)] p-0.5">
              <button
                type="button"
                class="flex-1 rounded-lg py-1 font-medium transition"
                :class="kind === 'task' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
                @click="kind = 'task'"
              >
                {{ t('editor.kindTask') }}
              </button>
              <button
                type="button"
                class="flex-1 rounded-lg py-1 font-medium transition"
                :class="kind === 'meeting' ? 'bg-[var(--surface)] text-[var(--accent-ink)] shadow-xs' : 'text-[var(--ink-muted)]'"
                @click="kind = 'meeting'"
              >
                {{ t('editor.kindMeeting') }}
              </button>
            </div>
          </div>

          <div>
            <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
              <span>{{ t('editor.quadrant') }}</span>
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
                {{ t('editor.important') }}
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
                {{ t('editor.urgent') }}
              </button>
            </div>
          </div>
        </div>

        <div>
          <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
            <span>{{ t('editor.schedule') }}</span>
          </label>
          <div class="flex rounded-xl bg-[var(--recessed)] p-0.5">
            <button
              type="button"
              :disabled="kind === 'meeting'"
              class="flex-1 rounded-lg py-1 font-medium transition disabled:opacity-40"
              :class="scheduleKind === 'none' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="scheduleKind = 'none'"
            >
              {{ t('editor.schedNone') }}
            </button>
            <button
              type="button"
              :disabled="kind === 'meeting'"
              class="flex-1 rounded-lg py-1 font-medium transition disabled:opacity-40"
              :class="scheduleKind === 'all_day' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="scheduleKind = 'all_day'"
            >
              {{ t('editor.schedAllDay') }}
            </button>
            <button
              type="button"
              class="flex-1 rounded-lg py-1 font-medium transition"
              :class="scheduleKind === 'timed' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs' : 'text-[var(--ink-muted)]'"
              @click="scheduleKind = 'timed'"
            >
              {{ t('editor.schedTimed') }}
            </button>
          </div>
        </div>

        <div v-if="scheduleKind === 'all_day'" class="grid grid-cols-2 gap-2.5">
          <div>
            <label class="mb-1 block font-medium text-[var(--ink-secondary)]">{{ t('editor.startDate') }}</label>
            <input
              v-model="startDate"
              type="date"
              class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            />
          </div>
          <div>
            <label class="mb-1 block font-medium text-[var(--ink-secondary)]">{{ t('editor.endDate') }}</label>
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
              <label class="mb-1 block font-medium text-[var(--ink-secondary)]">{{ t('editor.startTime') }}</label>
              <input
                v-model="startDateTime"
                type="datetime-local"
                class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              />
            </div>
            <div>
              <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
                <span>{{ t('editor.endTime') }}</span>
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
            <span class="font-medium text-[var(--ink-secondary)]">{{ t('editor.reminder') }}</span>
            <InfoTooltip :text="t('editor.reminderTip')" />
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

        <div v-if="scheduleKind !== 'none'" class="space-y-2 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-2.5">
          <div class="flex items-center gap-2">
            <Repeat class="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" />
            <span class="shrink-0 font-medium text-[var(--ink-secondary)]">{{ t('editor.recurrence') }}</span>
            <select
              v-model="recurrenceFreq"
              class="flex-1 rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-1 text-[var(--ink)] outline-none focus:border-[var(--accent)]"
            >
              <option value="none">{{ t('recurrence.none') }}</option>
              <option value="daily">{{ t('recurrence.daily') }}</option>
              <option value="weekdays">{{ t('recurrence.weekdaysFull') }}</option>
              <option value="weekly">{{ t('recurrence.weekly') }}</option>
              <option value="monthly">{{ t('recurrence.monthly') }}</option>
              <option value="yearly">{{ t('recurrence.yearly') }}</option>
            </select>
          </div>

          <div v-if="recurrenceFreq !== 'none'" class="space-y-2 pt-0.5">
            <div class="flex flex-wrap items-center gap-2">
              <div v-if="recurrenceFreq !== 'weekdays'" class="flex items-center gap-1.5">
                <span class="text-[11px] text-[var(--ink-muted)]">{{ t('recurrence.every') }}</span>
                <input
                  v-model.number="recurrenceInterval"
                  type="number"
                  min="1"
                  max="365"
                  class="tabular-nums w-14 rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-1 text-center text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                />
                <span class="text-[11px] text-[var(--ink-muted)]">
                  {{ t(`recurrence.unit.${recurrenceFreq}`) }}
                </span>
              </div>

              <div class="flex flex-1 items-center justify-end gap-1.5">
                <span class="text-[11px] text-[var(--ink-muted)]">{{ t('recurrence.until') }}</span>
                <input
                  v-model="recurrenceUntil"
                  type="date"
                  class="rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--ink)] outline-none focus:border-[var(--accent)]"
                />
              </div>
            </div>

            <div v-if="recurrenceFreq === 'weekly'" class="flex items-center gap-1">
              <button
                v-for="wd in WEEKDAY_OPTIONS"
                :key="wd.value"
                type="button"
                class="flex-1 rounded-lg border py-1 text-[11px] font-medium transition"
                :class="
                  recurrenceWeekdays.includes(wd.value)
                    ? 'border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                    : 'border-[var(--border)] bg-[var(--surface-subtle)] text-[var(--ink-muted)] hover:text-[var(--ink)]'
                "
                @click="toggleRecurrenceWeekday(wd.value)"
              >
                {{ wd.label }}
              </button>
            </div>
          </div>
        </div>

        <div class="space-y-1.5">
          <div class="flex items-center justify-between">
            <label class="flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
              <span>{{ t('editor.link') }}</span>
            </label>
            <button
              type="button"
              class="inline-flex items-center gap-1 rounded-lg px-2 py-0.5 text-[11px] font-medium text-[var(--accent-ink)] transition hover:bg-[var(--accent-soft)]"
              @click="addLinkRow"
            >
              <Plus class="h-3 w-3" />
              <span>{{ t('editor.addLink') }}</span>
            </button>
          </div>
          <div
            v-for="(item, idx) in links"
            :key="idx"
            class="flex items-center gap-1.5"
          >
            <button
              type="button"
              role="radio"
              :aria-checked="Boolean(item.is_primary)"
              :title="t('editor.primaryLinkTip')"
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition"
              :class="
                item.is_primary
                  ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                  : 'border-[var(--border-strong)] bg-[var(--surface)] hover:border-[var(--accent)]'
              "
              @click="setPrimaryLinkRow(idx)"
            >
              <span
                v-if="item.is_primary"
                class="h-2 w-2 rounded-full bg-[var(--accent)]"
              />
            </button>
            <input
              v-model="item.label"
              type="text"
              :placeholder="t('editor.linkLabelPlaceholder')"
              class="w-28 shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none focus:border-[var(--accent)]"
            />
            <div class="relative min-w-0 flex-1">
              <Link2 class="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--ink-muted)]" />
              <input
                v-model="item.url"
                type="url"
                :placeholder="t('editor.linkPlaceholder')"
                class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] py-1.5 pr-2.5 pl-8 text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none focus:border-[var(--accent)]"
              />
            </div>
            <button
              v-if="item.url.trim()"
              type="button"
              class="shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--accent-ink)] transition hover:bg-[var(--accent-soft)]"
              :title="t('editor.open')"
              @click="openExternalUrl(item.url)"
            >
              <ExternalLink class="h-3.5 w-3.5" />
            </button>
            <button
              v-if="links.length > 1 || item.label.trim() || item.url.trim()"
              type="button"
              class="shrink-0 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--ink-muted)] transition hover:border-[#C5503B]/40 hover:text-[#C5503B]"
              :title="t('editor.delete')"
              @click="removeLinkRow(idx)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div>
          <label class="mb-1 flex items-center gap-1 font-medium text-[var(--ink-secondary)]">
            <span>{{ t('editor.notes') }}</span>
          </label>
          <textarea
            v-model="notes"
            rows="3"
            :placeholder="t('editor.notesPlaceholder')"
            class="w-full resize-none rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-2 text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none focus:border-[var(--accent)]"
          />
        </div>

        <div v-if="isEditMode" class="rounded-xl border border-[var(--border)] bg-[var(--surface)] p-2.5">
          <div class="mb-1.5 flex items-center justify-between">
            <span class="font-medium text-[var(--ink-secondary)]">
              {{ t('editor.subtasks') }}
              <span v-if="directSubtasks.length > 0" class="tabular-nums text-[var(--ink-muted)]">
                ({{ directSubtasks.filter((s) => s.completed_at !== null).length }}/{{ directSubtasks.length }})
              </span>
            </span>
            <button
              type="button"
              class="inline-flex items-center gap-1 rounded-lg bg-[var(--recessed)] px-2 py-0.5 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:text-[var(--ink-strong)]"
              @click="handleAddChildSubtask"
            >
              <Plus class="h-3 w-3" />
              <span>{{ t('editor.addSubtask') }}</span>
            </button>
          </div>
          <ul v-if="directSubtasks.length > 0" class="max-h-28 space-y-1 overflow-y-auto">
            <li
              v-for="sub in directSubtasks"
              :key="sub.id"
              class="flex items-center gap-2 rounded-lg px-1.5 py-1 transition hover:bg-[var(--recessed)]"
            >
              <button
                type="button"
                class="flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full border transition"
                :class="
                  sub.completed_at
                    ? 'border-[var(--accent)] bg-[var(--accent)] text-white'
                    : 'border-[var(--border-strong)] hover:border-[var(--accent)]'
                "
                @click="emit('toggleComplete', sub.id, sub.completed_at === null)"
              >
                <Check v-if="sub.completed_at" class="h-2 w-2 stroke-[3]" />
              </button>
              <button
                type="button"
                class="min-w-0 flex-1 truncate text-left"
                :class="sub.completed_at ? 'text-[var(--ink-muted)] line-through' : 'text-[var(--ink)]'"
                @click="emit('editTodo', sub)"
              >
                {{ sub.title }}
              </button>
            </li>
          </ul>
          <p v-else class="text-[11px] text-[var(--ink-muted)]">
            {{ t('editor.subtasksEmpty') }}
          </p>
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
            <span>{{ t('editor.delete') }}</span>
          </button>
          <span v-else class="text-[10px] text-[var(--ink-muted)]">⌘/Ctrl + Enter</span>

          <div class="flex gap-2">
            <button
              type="button"
              class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 py-1.5 font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)]"
              @click="emit('close')"
            >
              {{ t('editor.cancel') }}
            </button>
            <button
              type="submit"
              class="rounded-xl bg-[var(--accent)] px-4 py-1.5 font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
            >
              {{ isEditMode ? t('editor.save') : t('editor.create') }}
            </button>
          </div>
        </footer>
      </form>
    </div>
  </div>
  </Transition>
</template>
