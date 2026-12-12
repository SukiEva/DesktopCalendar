<script setup lang="ts">
import { computed, ref } from 'vue';
import { ChevronLeft, ChevronRight, Plus, Video } from 'lucide-vue-next';
import {
  formatLocalDate,
  formatTimeHm,
  type CreateTodoInput,
  type Schedule,
  type Todo,
} from '@/types/domain';

const props = defineProps<{
  todos: Todo[];
  mode: 'month' | 'week';
}>();

const emit = defineEmits<{
  'update:mode': [mode: 'month' | 'week'];
  create: [input: CreateTodoInput];
  reschedule: [id: string, schedule: Schedule];
  edit: [todo: Todo];
}>();

const cursorDate = ref(new Date());
const dragOverDate = ref<string | null>(null);
const creatingDate = ref<string | null>(null);
const draftTitle = ref('');

const WEEKDAYS = ['一', '二', '三', '四', '五', '六', '日'];
const todayStr = formatLocalDate(new Date());

const headerTitle = computed(() => {
  const y = cursorDate.value.getFullYear();
  const m = cursorDate.value.getMonth() + 1;
  return `${y} 年 ${m} 月`;
});

const monthCells = computed(() => {
  const y = cursorDate.value.getFullYear();
  const m = cursorDate.value.getMonth();
  const firstOfMonth = new Date(y, m, 1);
  const mondayOffset = (firstOfMonth.getDay() + 6) % 7;
  const start = new Date(y, m, 1 - mondayOffset);

  const cells: Array<{ dateStr: string; day: number; inMonth: boolean }> = [];
  for (let i = 0; i < 42; i++) {
    const d = new Date(start);
    d.setDate(start.getDate() + i);
    cells.push({
      dateStr: formatLocalDate(d),
      day: d.getDate(),
      inMonth: d.getMonth() === m,
    });
  }
  return cells;
});

const weekDays = computed(() => {
  const base = new Date(cursorDate.value);
  const mondayOffset = (base.getDay() + 6) % 7;
  const monday = new Date(base);
  monday.setDate(base.getDate() - mondayOffset);
  return Array.from({ length: 7 }, (_, i) => {
    const d = new Date(monday);
    d.setDate(monday.getDate() + i);
    return {
      dateStr: formatLocalDate(d),
      label: `${WEEKDAYS[i]} ${d.getMonth() + 1}/${d.getDate()}`,
    };
  });
});

function todosOnDate(dateStr: string): Todo[] {
  return props.todos
    .filter((t) => {
      if (t.schedule.kind === 'none') return false;
      if (t.schedule.kind === 'all_day') {
        return dateStr >= t.schedule.start_date && dateStr <= t.schedule.end_date;
      }
      return formatLocalDate(new Date(t.schedule.start_at * 1000)) === dateStr;
    })
    .sort((a, b) => {
      if (a.schedule.kind === 'all_day' && b.schedule.kind === 'timed') return -1;
      if (a.schedule.kind === 'timed' && b.schedule.kind === 'all_day') return 1;
      if (a.schedule.kind === 'timed' && b.schedule.kind === 'timed') {
        return a.schedule.start_at - b.schedule.start_at;
      }
      return a.created_at - b.created_at;
    });
}

function stepPeriod(delta: number) {
  const next = new Date(cursorDate.value);
  if (props.mode === 'month') {
    next.setMonth(next.getMonth() + delta);
  } else {
    next.setDate(next.getDate() + delta * 7);
  }
  cursorDate.value = next;
}

function goToday() {
  cursorDate.value = new Date();
}

function openCreateOnDate(dateStr: string) {
  creatingDate.value = dateStr;
  draftTitle.value = '';
}

function submitCreateOnDate(dateStr: string) {
  const title = draftTitle.value.trim();
  if (!title) {
    creatingDate.value = null;
    return;
  }
  emit('create', {
    title,
    kind: 'task',
    schedule: { kind: 'all_day', start_date: dateStr, end_date: dateStr },
  });
  draftTitle.value = '';
  creatingDate.value = null;
}

function onDragStart(e: DragEvent, todo: Todo) {
  e.dataTransfer?.setData('text/todo-id', todo.id);
  e.dataTransfer!.effectAllowed = 'move';
}

function onDropDate(e: DragEvent, dateStr: string) {
  dragOverDate.value = null;
  const todoId = e.dataTransfer?.getData('text/todo-id');
  if (!todoId) return;
  const existing = props.todos.find((t) => t.id === todoId);
  if (existing && existing.schedule.kind === 'timed') {
    const oldStart = new Date(existing.schedule.start_at * 1000);
    const [y, m, d] = dateStr.split('-').map(Number);
    const newStart = new Date(y, m - 1, d, oldStart.getHours(), oldStart.getMinutes(), 0);
    const newStartSec = Math.floor(newStart.getTime() / 1000);
    const duration =
      existing.schedule.end_at !== null
        ? existing.schedule.end_at - existing.schedule.start_at
        : null;
    emit('reschedule', todoId, {
      kind: 'timed',
      start_at: newStartSec,
      end_at: duration !== null ? newStartSec + duration : null,
    });
    return;
  }
  emit('reschedule', todoId, {
    kind: 'all_day',
    start_date: dateStr,
    end_date: dateStr,
  });
}
</script>

<template>
  <div class="flex h-full flex-col gap-2">
    <header class="flex items-center justify-between px-1">
      <div class="flex items-center gap-1.5">
        <h2 class="text-sm font-semibold text-slate-100">{{ headerTitle }}</h2>
        <button
          type="button"
          class="rounded-md px-1.5 py-0.5 text-[11px] text-slate-400 hover:bg-white/10 hover:text-slate-100"
          @click="goToday"
        >
          今天
        </button>
      </div>

      <div class="flex items-center gap-2">
        <div class="flex rounded-lg bg-slate-900/70 p-0.5 text-[11px]">
          <button
            type="button"
            class="rounded-md px-2 py-0.5 transition"
            :class="mode === 'month' ? 'bg-sky-500/30 text-sky-100' : 'text-slate-400 hover:text-slate-200'"
            @click="emit('update:mode', 'month')"
          >
            月
          </button>
          <button
            type="button"
            class="rounded-md px-2 py-0.5 transition"
            :class="mode === 'week' ? 'bg-sky-500/30 text-sky-100' : 'text-slate-400 hover:text-slate-200'"
            @click="emit('update:mode', 'week')"
          >
            周
          </button>
        </div>

        <div class="flex items-center gap-0.5">
          <button
            type="button"
            class="rounded p-1 text-slate-400 hover:bg-white/10 hover:text-slate-100"
            @click="stepPeriod(-1)"
          >
            <ChevronLeft class="h-4 w-4" />
          </button>
          <button
            type="button"
            class="rounded p-1 text-slate-400 hover:bg-white/10 hover:text-slate-100"
            @click="stepPeriod(1)"
          >
            <ChevronRight class="h-4 w-4" />
          </button>
        </div>
      </div>
    </header>

    <!-- Month View -->
    <div v-if="mode === 'month'" class="flex min-h-0 flex-1 flex-col">
      <div class="grid grid-cols-7 pb-1 text-center text-[11px] text-slate-400">
        <span v-for="w in WEEKDAYS" :key="w">周{{ w }}</span>
      </div>

      <div class="grid min-h-0 flex-1 grid-cols-7 grid-rows-6 gap-1">
        <div
          v-for="cell in monthCells"
          :key="cell.dateStr"
          class="group flex min-h-0 flex-col rounded-lg border p-1 transition"
          :class="[
            cell.inMonth
              ? 'border-white/10 bg-slate-900/45'
              : 'border-white/5 bg-slate-950/30 text-slate-500',
            cell.dateStr === todayStr ? 'border-sky-400/60 bg-sky-500/[0.08]' : '',
            dragOverDate === cell.dateStr ? 'ring-2 ring-sky-400' : '',
          ]"
          @dragover.prevent="dragOverDate = cell.dateStr"
          @dragleave="dragOverDate = null"
          @drop.prevent="onDropDate($event, cell.dateStr)"
        >
          <div class="mb-0.5 flex items-center justify-between">
            <span
              class="text-[11px] font-medium"
              :class="cell.dateStr === todayStr ? 'text-sky-300' : ''"
            >
              {{ cell.day }}
            </span>
            <button
              type="button"
              class="opacity-0 rounded p-0.5 text-slate-400 hover:bg-white/10 hover:text-slate-100 group-hover:opacity-100"
              title="在此日新建待办"
              @click="openCreateOnDate(cell.dateStr)"
            >
              <Plus class="h-3 w-3" />
            </button>
          </div>

          <input
            v-if="creatingDate === cell.dateStr"
            v-model="draftTitle"
            type="text"
            autofocus
            placeholder="新建..."
            class="mb-1 w-full rounded border border-sky-400/60 bg-slate-950/90 px-1 py-0.5 text-[10px] text-slate-100 outline-none"
            @keydown.enter.prevent="submitCreateOnDate(cell.dateStr)"
            @keydown.escape="creatingDate = null"
            @blur="submitCreateOnDate(cell.dateStr)"
          />

          <div class="min-h-0 flex-1 space-y-0.5 overflow-y-auto">
            <div
              v-for="todo in todosOnDate(cell.dateStr)"
              :key="todo.id"
              draggable="true"
              class="flex cursor-pointer items-center gap-1 truncate rounded px-1 py-0.5 text-[10px] transition"
              :class="
                todo.completed_at
                  ? 'bg-slate-800/40 text-slate-500 line-through'
                  : todo.kind === 'meeting'
                    ? 'bg-violet-500/25 text-violet-100 hover:bg-violet-500/35'
                    : 'bg-sky-500/20 text-sky-100 hover:bg-sky-500/30'
              "
              @dragstart="onDragStart($event, todo)"
              @click="emit('edit', todo)"
            >
              <Video v-if="todo.kind === 'meeting'" class="h-2.5 w-2.5 shrink-0" />
              <span v-if="todo.schedule.kind === 'timed'" class="shrink-0 opacity-80">
                {{ formatTimeHm(todo.schedule.start_at) }}
              </span>
              <span class="truncate">{{ todo.title }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Week View -->
    <div v-else class="grid min-h-0 flex-1 grid-cols-7 gap-1.5">
      <div
        v-for="day in weekDays"
        :key="day.dateStr"
        class="flex min-h-0 flex-col rounded-xl border p-2 transition"
        :class="[
          day.dateStr === todayStr
            ? 'border-sky-400/60 bg-sky-500/[0.08]'
            : 'border-white/10 bg-slate-900/45',
          dragOverDate === day.dateStr ? 'ring-2 ring-sky-400' : '',
        ]"
        @dragover.prevent="dragOverDate = day.dateStr"
        @dragleave="dragOverDate = null"
        @drop.prevent="onDropDate($event, day.dateStr)"
      >
        <div class="mb-2 flex items-center justify-between border-b border-white/10 pb-1">
          <span
            class="text-[11px] font-medium"
            :class="day.dateStr === todayStr ? 'text-sky-300' : 'text-slate-300'"
          >
            {{ day.label }}
          </span>
          <button
            type="button"
            class="rounded p-0.5 text-slate-400 hover:bg-white/10 hover:text-slate-100"
            @click="openCreateOnDate(day.dateStr)"
          >
            <Plus class="h-3 w-3" />
          </button>
        </div>

        <input
          v-if="creatingDate === day.dateStr"
          v-model="draftTitle"
          type="text"
          autofocus
          placeholder="新建待办..."
          class="mb-1.5 w-full rounded border border-sky-400/60 bg-slate-950/90 px-1.5 py-1 text-[11px] text-slate-100 outline-none"
          @keydown.enter.prevent="submitCreateOnDate(day.dateStr)"
          @keydown.escape="creatingDate = null"
          @blur="submitCreateOnDate(day.dateStr)"
        />

        <div class="min-h-0 flex-1 space-y-1.5 overflow-y-auto">
          <div
            v-for="todo in todosOnDate(day.dateStr)"
            :key="todo.id"
            draggable="true"
            class="cursor-pointer rounded-lg px-2 py-1.5 text-[11px] transition"
            :class="
              todo.completed_at
                ? 'bg-slate-800/40 text-slate-500 line-through'
                : todo.kind === 'meeting'
                  ? 'bg-violet-500/25 text-violet-100 hover:bg-violet-500/35'
                  : 'bg-sky-500/20 text-sky-100 hover:bg-sky-500/30'
            "
            @dragstart="onDragStart($event, todo)"
            @click="emit('edit', todo)"
          >
            <div v-if="todo.schedule.kind === 'timed'" class="text-[10px] opacity-80">
              {{ formatTimeHm(todo.schedule.start_at) }}
              <template v-if="todo.schedule.end_at">
                – {{ formatTimeHm(todo.schedule.end_at) }}
              </template>
            </div>
            <div class="font-medium leading-snug">{{ todo.title }}</div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
