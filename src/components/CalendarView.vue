<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { ChevronLeft, ChevronRight, Plus, Video, X } from 'lucide-vue-next';
import {
  formatLocalDate,
  formatTimeHm,
  type CreateTodoInput,
  type Schedule,
  type Todo,
  type TodoKind,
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
const dragOverKey = ref<string | null>(null);
const creatingDate = ref<string | null>(null);
const draftTitle = ref('');

// Week timeline state
const HOUR_HEIGHT = 48; // px per hour
const HOURS = Array.from({ length: 24 }, (_, i) => i);
const timelineRef = ref<HTMLElement | null>(null);
const nowMinutes = ref(getNowMinutes());
let nowTimer: number | null = null;

// Drag-select / click-to-create timed slot in Week View
const selectingSlot = ref<{
  dateStr: string;
  anchorMin: number;
  currentMin: number;
} | null>(null);
const slotComposer = ref<{
  dateStr: string;
  startMin: number;
  endMin: number;
  title: string;
  kind: TodoKind;
} | null>(null);

const WEEKDAYS = ['一', '二', '三', '四', '五', '六', '日'];
const todayStr = formatLocalDate(new Date());

function getNowMinutes(): number {
  const d = new Date();
  return d.getHours() * 60 + d.getMinutes();
}

onMounted(() => {
  nowTimer = window.setInterval(() => {
    nowMinutes.value = getNowMinutes();
  }, 60_000);
});

onUnmounted(() => {
  if (nowTimer !== null) window.clearInterval(nowTimer);
});

watch(
  () => props.mode,
  async (m) => {
    if (m === 'week') {
      await nextTick();
      if (timelineRef.value) {
        timelineRef.value.scrollTop = 8 * HOUR_HEIGHT - 16;
      }
    }
  },
  { immediate: true },
);

const headerTitle = computed(() => {
  const y = cursorDate.value.getFullYear();
  const m = cursorDate.value.getMonth() + 1;
  return `${y} 年 ${m} 月`;
});

// --- Month View with 6 week rows & multi-day spanning bars ---
interface MonthCell {
  dateStr: string;
  day: number;
  inMonth: boolean;
}

interface SpanBar {
  todo: Todo;
  colStart: number; // 0..6
  colSpan: number; // 1..7
  lane: number;
  continuesLeft: boolean;
  continuesRight: boolean;
}

const monthWeeks = computed(() => {
  const y = cursorDate.value.getFullYear();
  const m = cursorDate.value.getMonth();
  const firstOfMonth = new Date(y, m, 1);
  const mondayOffset = (firstOfMonth.getDay() + 6) % 7;
  const gridStart = new Date(y, m, 1 - mondayOffset);

  const weeks: Array<{
    key: string;
    days: MonthCell[];
    spans: SpanBar[];
    laneCount: number;
  }> = [];

  for (let w = 0; w < 6; w++) {
    const days: MonthCell[] = [];
    for (let d = 0; d < 7; d++) {
      const dt = new Date(gridStart);
      dt.setDate(gridStart.getDate() + w * 7 + d);
      days.push({
        dateStr: formatLocalDate(dt),
        day: dt.getDate(),
        inMonth: dt.getMonth() === m,
      });
    }
    const weekStartStr = days[0].dateStr;
    const weekEndStr = days[6].dateStr;

    // Collect multi-day all_day todos intersecting this week
    const multiDayTodos = props.todos
      .filter((t) => {
        if (t.schedule.kind !== 'all_day') return false;
        if (t.schedule.start_date === t.schedule.end_date) return false;
        return t.schedule.end_date >= weekStartStr && t.schedule.start_date <= weekEndStr;
      })
      .sort((a, b) => {
        const sa = a.schedule.kind === 'all_day' ? a.schedule.start_date : '';
        const sb = b.schedule.kind === 'all_day' ? b.schedule.start_date : '';
        if (sa !== sb) return sa.localeCompare(sb);
        const ea = a.schedule.kind === 'all_day' ? a.schedule.end_date : '';
        const eb = b.schedule.kind === 'all_day' ? b.schedule.end_date : '';
        return eb.localeCompare(ea);
      });

    // Greedy lane allocation
    const laneOccupied: boolean[][] = [];
    const spans: SpanBar[] = [];
    for (const todo of multiDayTodos) {
      if (todo.schedule.kind !== 'all_day') continue;
      const startDate = todo.schedule.start_date;
      const endDate = todo.schedule.end_date;
      const colStart = startDate <= weekStartStr ? 0 : days.findIndex((c) => c.dateStr === startDate);
      const colEnd = endDate >= weekEndStr ? 6 : days.findIndex((c) => c.dateStr === endDate);
      if (colStart < 0 || colEnd < colStart) continue;

      let lane = 0;
      while (true) {
        if (!laneOccupied[lane]) laneOccupied[lane] = Array(7).fill(false);
        let fits = true;
        for (let c = colStart; c <= colEnd; c++) {
          if (laneOccupied[lane][c]) {
            fits = false;
            break;
          }
        }
        if (fits) {
          for (let c = colStart; c <= colEnd; c++) laneOccupied[lane][c] = true;
          break;
        }
        lane++;
      }

      spans.push({
        todo,
        colStart,
        colSpan: colEnd - colStart + 1,
        lane,
        continuesLeft: startDate < weekStartStr,
        continuesRight: endDate > weekEndStr,
      });
    }

    weeks.push({
      key: weekStartStr,
      days,
      spans,
      laneCount: laneOccupied.length,
    });
  }

  return weeks;
});

function singleDayTodosOnDate(dateStr: string): Todo[] {
  return props.todos
    .filter((t) => {
      if (t.schedule.kind === 'none') return false;
      if (t.schedule.kind === 'all_day') {
        return t.schedule.start_date === t.schedule.end_date && t.schedule.start_date === dateStr;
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

// --- Week View Timeline ---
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
      weekday: `周${WEEKDAYS[i]}`,
      dayNum: `${d.getMonth() + 1}/${d.getDate()}`,
    };
  });
});

function allDayTodosOnDate(dateStr: string): Todo[] {
  return props.todos.filter(
    (t) =>
      t.schedule.kind === 'all_day' &&
      dateStr >= t.schedule.start_date &&
      dateStr <= t.schedule.end_date,
  );
}

interface PositionedTimedTodo {
  todo: Todo;
  topPx: number;
  heightPx: number;
  colIndex: number;
  totalCols: number;
}

function timedTodosOnDate(dateStr: string): PositionedTimedTodo[] {
  const items = props.todos
    .filter(
      (t) =>
        t.schedule.kind === 'timed' &&
        formatLocalDate(new Date(t.schedule.start_at * 1000)) === dateStr,
    )
    .sort((a, b) => {
      const sa = a.schedule.kind === 'timed' ? a.schedule.start_at : 0;
      const sb = b.schedule.kind === 'timed' ? b.schedule.start_at : 0;
      return sa - sb;
    });

  const blocks = items.map((todo) => {
    const s = todo.schedule as Extract<Schedule, { kind: 'timed' }>;
    const startDt = new Date(s.start_at * 1000);
    const startMin = startDt.getHours() * 60 + startDt.getMinutes();
    const durationMin =
      s.end_at !== null ? Math.max(25, Math.round((s.end_at - s.start_at) / 60)) : 30;
    const endMin = Math.min(24 * 60, startMin + durationMin);
    return { todo, startMin, endMin };
  });

  // Simple overlap column assignment
  const positioned: PositionedTimedTodo[] = [];
  const activeCols: Array<{ endMin: number }> = [];

  for (const b of blocks) {
    let col = activeCols.findIndex((c) => c.endMin <= b.startMin);
    if (col === -1) {
      col = activeCols.length;
      activeCols.push({ endMin: b.endMin });
    } else {
      activeCols[col].endMin = b.endMin;
    }
    positioned.push({
      todo: b.todo,
      topPx: (b.startMin / 60) * HOUR_HEIGHT,
      heightPx: Math.max(22, ((b.endMin - b.startMin) / 60) * HOUR_HEIGHT),
      colIndex: col,
      totalCols: 1,
    });
  }

  // Compute concurrent max columns per cluster
  for (let i = 0; i < positioned.length; i++) {
    const bi = blocks[i];
    let maxCol = positioned[i].colIndex;
    for (let j = 0; j < positioned.length; j++) {
      const bj = blocks[j];
      if (bi.startMin < bj.endMin && bj.startMin < bi.endMin) {
        maxCol = Math.max(maxCol, positioned[j].colIndex);
      }
    }
    positioned[i].totalCols = maxCol + 1;
  }

  return positioned;
}

function formatMinHm(mins: number): string {
  const clamped = Math.max(0, Math.min(24 * 60, mins));
  const h = Math.floor(clamped / 60);
  const m = clamped % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}

function startSlotSelect(e: MouseEvent, dateStr: string) {
  if ((e.target as HTMLElement).closest('[data-todo-block]')) return;
  const colEl = e.currentTarget as HTMLElement;
  const rect = colEl.getBoundingClientRect();
  const rawMin = ((e.clientY - rect.top) / HOUR_HEIGHT) * 60;
  const snapped = Math.max(0, Math.min(23 * 60 + 30, Math.floor(rawMin / 30) * 30));

  selectingSlot.value = { dateStr, anchorMin: snapped, currentMin: snapped + 60 };

  const onMove = (moveEvt: MouseEvent) => {
    if (!selectingSlot.value) return;
    const mRaw = ((moveEvt.clientY - rect.top) / HOUR_HEIGHT) * 60;
    const mSnap = Math.max(0, Math.min(24 * 60, Math.round(mRaw / 30) * 30));
    selectingSlot.value.currentMin = mSnap;
  };

  const onUp = () => {
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', onUp);
    if (!selectingSlot.value) return;
    const s = selectingSlot.value;
    const startMin = Math.min(s.anchorMin, s.currentMin);
    const endMin = Math.max(startMin + 30, Math.max(s.anchorMin, s.currentMin));
    selectingSlot.value = null;
    slotComposer.value = {
      dateStr: s.dateStr,
      startMin,
      endMin: Math.min(24 * 60, endMin),
      title: '',
      kind: 'meeting',
    };
  };

  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
}

function submitSlotComposer() {
  const c = slotComposer.value;
  if (!c) return;
  const title = c.title.trim();
  if (!title) {
    slotComposer.value = null;
    return;
  }
  const [y, m, d] = c.dateStr.split('-').map(Number);
  const startDt = new Date(y, m - 1, d, Math.floor(c.startMin / 60), c.startMin % 60, 0);
  const endDt = new Date(y, m - 1, d, Math.floor(c.endMin / 60), c.endMin % 60, 0);
  emit('create', {
    title,
    kind: c.kind,
    schedule: {
      kind: 'timed',
      start_at: Math.floor(startDt.getTime() / 1000),
      end_at: Math.floor(endDt.getTime() / 1000),
    },
  });
  slotComposer.value = null;
}

// --- Shared Navigation & Drag-Drop ---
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
  dragOverKey.value = null;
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
  if (existing && existing.schedule.kind === 'all_day') {
    const oldStart = new Date(`${existing.schedule.start_date}T00:00:00`);
    const oldEnd = new Date(`${existing.schedule.end_date}T00:00:00`);
    const spanDays = Math.max(0, Math.round((oldEnd.getTime() - oldStart.getTime()) / 86_400_000));
    const newStart = new Date(`${dateStr}T00:00:00`);
    const newEnd = new Date(newStart);
    newEnd.setDate(newStart.getDate() + spanDays);
    emit('reschedule', todoId, {
      kind: 'all_day',
      start_date: dateStr,
      end_date: formatLocalDate(newEnd),
    });
    return;
  }
  emit('reschedule', todoId, {
    kind: 'all_day',
    start_date: dateStr,
    end_date: dateStr,
  });
}

function onDropTimelineHour(e: DragEvent, dateStr: string, hour: number) {
  dragOverKey.value = null;
  const todoId = e.dataTransfer?.getData('text/todo-id');
  if (!todoId) return;
  const existing = props.todos.find((t) => t.id === todoId);
  const [y, m, d] = dateStr.split('-').map(Number);
  const newStart = new Date(y, m - 1, d, hour, 0, 0);
  const newStartSec = Math.floor(newStart.getTime() / 1000);
  let durationSec = 3600;
  if (existing && existing.schedule.kind === 'timed' && existing.schedule.end_at !== null) {
    durationSec = Math.max(1800, existing.schedule.end_at - existing.schedule.start_at);
  }
  emit('reschedule', todoId, {
    kind: 'timed',
    start_at: newStartSec,
    end_at: newStartSec + durationSec,
  });
}
</script>

<template>
  <div class="relative flex h-full flex-col gap-2.5">
    <header class="flex items-center justify-between px-1">
      <div class="flex items-center gap-2">
        <h2 class="font-editorial text-base font-semibold tracking-tight text-[#1F1E1C]">
          {{ headerTitle }}
        </h2>
        <button
          type="button"
          class="rounded-lg border border-[#E2DDD2] bg-white/80 px-2 py-0.5 text-[11px] font-medium text-[#57534C] transition hover:bg-white hover:text-[#1F1E1C]"
          @click="goToday"
        >
          今天
        </button>
      </div>

      <div class="flex items-center gap-2">
        <div class="flex rounded-xl bg-[#ECE8DF] p-0.5 text-[11px]">
          <button
            type="button"
            class="rounded-lg px-2.5 py-0.5 font-medium transition"
            :class="
              mode === 'month'
                ? 'bg-white text-[#1F1E1C] shadow-[0_1px_2px_rgba(36,34,31,0.08)]'
                : 'text-[#6F6B63] hover:text-[#24221F]'
            "
            @click="emit('update:mode', 'month')"
          >
            月
          </button>
          <button
            type="button"
            class="rounded-lg px-2.5 py-0.5 font-medium transition"
            :class="
              mode === 'week'
                ? 'bg-white text-[#1F1E1C] shadow-[0_1px_2px_rgba(36,34,31,0.08)]'
                : 'text-[#6F6B63] hover:text-[#24221F]'
            "
            @click="emit('update:mode', 'week')"
          >
            周
          </button>
        </div>

        <div class="flex items-center gap-0.5">
          <button
            type="button"
            class="rounded-lg p-1 text-[#767168] transition hover:bg-white/80 hover:text-[#1F1E1C]"
            @click="stepPeriod(-1)"
          >
            <ChevronLeft class="h-4 w-4" />
          </button>
          <button
            type="button"
            class="rounded-lg p-1 text-[#767168] transition hover:bg-white/80 hover:text-[#1F1E1C]"
            @click="stepPeriod(1)"
          >
            <ChevronRight class="h-4 w-4" />
          </button>
        </div>
      </div>
    </header>

    <!-- Month View (6 week rows with continuous multi-day spanning bars) -->
    <div v-if="mode === 'month'" class="flex min-h-0 flex-1 flex-col">
      <div class="grid grid-cols-7 pb-1.5 text-center text-[11px] font-medium text-[#8C877E]">
        <span v-for="w in WEEKDAYS" :key="w">周{{ w }}</span>
      </div>

      <div class="grid min-h-0 flex-1 grid-rows-6 gap-1.5">
        <div v-for="week in monthWeeks" :key="week.key" class="relative grid min-h-0 grid-cols-7 gap-1.5">
          <!-- Day Cells -->
          <div
            v-for="cell in week.days"
            :key="cell.dateStr"
            class="group flex min-h-0 flex-col rounded-xl border p-1.5 transition"
            :class="[
              cell.inMonth
                ? 'border-[#E7E3D9] bg-white/85'
                : 'border-[#EFECE5] bg-[#F2EFE8]/60 text-[#A9A398]',
              cell.dateStr === todayStr ? 'border-[#D97757]/55 bg-[#FDF8F5]' : '',
              dragOverKey === cell.dateStr ? 'ring-2 ring-[#D97757]/70' : '',
            ]"
            @dragover.prevent="dragOverKey = cell.dateStr"
            @dragleave="dragOverKey = null"
            @drop.prevent="onDropDate($event, cell.dateStr)"
          >
            <div class="mb-0.5 flex items-center justify-between">
              <span
                class="tabular-nums flex h-5 min-w-5 items-center justify-center rounded-full px-1 text-[11px] font-medium"
                :class="
                  cell.dateStr === todayStr
                    ? 'bg-[#D97757] text-white'
                    : cell.inMonth
                      ? 'text-[#3B3834]'
                      : 'text-[#B2ACA1]'
                "
              >
                {{ cell.day }}
              </span>
              <button
                type="button"
                class="opacity-0 rounded-md p-0.5 text-[#8C877E] transition hover:bg-black/5 hover:text-[#1F1E1C] group-hover:opacity-100"
                title="在此日新建待办"
                @click="openCreateOnDate(cell.dateStr)"
              >
                <Plus class="h-3 w-3" />
              </button>
            </div>

            <!-- Reserve vertical space for multi-day spanning bars in this week -->
            <div
              v-if="week.laneCount > 0"
              class="shrink-0"
              :style="{ height: `${week.laneCount * 20}px` }"
            />

            <input
              v-if="creatingDate === cell.dateStr"
              v-model="draftTitle"
              type="text"
              autofocus
              placeholder="新建..."
              class="mb-1 w-full rounded-lg border border-[#D97757]/60 bg-white px-1.5 py-0.5 text-[10px] text-[#24221F] outline-none"
              @keydown.enter.prevent="submitCreateOnDate(cell.dateStr)"
              @keydown.escape="creatingDate = null"
              @blur="submitCreateOnDate(cell.dateStr)"
            />

            <div class="min-h-0 flex-1 space-y-0.5 overflow-y-auto">
              <div
                v-for="todo in singleDayTodosOnDate(cell.dateStr)"
                :key="todo.id"
                draggable="true"
                class="flex cursor-pointer items-center gap-1 truncate rounded-md px-1.5 py-0.5 text-[10px] font-medium transition"
                :class="
                  todo.completed_at
                    ? 'bg-[#EFECE5] text-[#A29C92] line-through'
                    : todo.kind === 'meeting'
                      ? 'bg-[#D97757]/14 text-[#A94D30] hover:bg-[#D97757]/22'
                      : 'bg-[#5B8A72]/14 text-[#355D49] hover:bg-[#5B8A72]/22'
                "
                @dragstart="onDragStart($event, todo)"
                @click="emit('edit', todo)"
              >
                <Video v-if="todo.kind === 'meeting'" class="h-2.5 w-2.5 shrink-0" />
                <span v-if="todo.schedule.kind === 'timed'" class="tabular-nums shrink-0 opacity-80">
                  {{ formatTimeHm(todo.schedule.start_at) }}
                </span>
                <span class="truncate">{{ todo.title }}</span>
              </div>
            </div>
          </div>

          <!-- Multi-day Spanning Bars Overlay -->
          <div
            v-if="week.spans.length > 0"
            class="pointer-events-none absolute inset-x-0 top-[26px] z-10"
          >
            <div
              v-for="bar in week.spans"
              :key="`${week.key}-${bar.todo.id}`"
              draggable="true"
              class="pointer-events-auto absolute flex h-[18px] cursor-pointer items-center truncate px-2 text-[10px] font-medium transition"
              :class="[
                bar.todo.completed_at
                  ? 'bg-[#E6E2D8] text-[#9A948A] line-through'
                  : 'bg-[#5B8A72]/18 text-[#2F5542] hover:bg-[#5B8A72]/28',
                bar.continuesLeft ? 'rounded-l-none' : 'rounded-l-md',
                bar.continuesRight ? 'rounded-r-none' : 'rounded-r-md',
              ]"
              :style="{
                top: `${bar.lane * 20}px`,
                left: `calc(${(bar.colStart / 7) * 100}% + 4px)`,
                width: `calc(${(bar.colSpan / 7) * 100}% - 8px)`,
              }"
              @dragstart="onDragStart($event, bar.todo)"
              @click="emit('edit', bar.todo)"
            >
              <span class="truncate">{{ bar.todo.title }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Week View (All-day row + 24h vertical timeline with drag-select slot creation) -->
    <div v-else class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-[#E5E1D8] bg-white/85">
      <!-- Day headers + All-day strip -->
      <div class="grid shrink-0 grid-cols-[46px_repeat(7,minmax(0,1fr))] border-b border-[#E7E3D9] bg-[#FAF9F5]">
        <div class="flex items-center justify-center border-r border-[#E7E3D9] text-[10px] font-medium text-[#8C877E]">
          全天
        </div>
        <div
          v-for="day in weekDays"
          :key="day.dateStr"
          class="flex min-w-0 flex-col border-r border-[#E7E3D9] p-1.5 last:border-r-0"
          :class="[
            day.dateStr === todayStr ? 'bg-[#FDF6F2]' : '',
            dragOverKey === `allday-${day.dateStr}` ? 'ring-2 ring-inset ring-[#D97757]/60' : '',
          ]"
          @dragover.prevent="dragOverKey = `allday-${day.dateStr}`"
          @dragleave="dragOverKey = null"
          @drop.prevent="onDropDate($event, day.dateStr)"
        >
          <div class="mb-1 flex items-center justify-between">
            <span
              class="tabular-nums text-[11px] font-semibold"
              :class="day.dateStr === todayStr ? 'text-[#D97757]' : 'text-[#4F4B45]'"
            >
              {{ day.weekday }} {{ day.dayNum }}
            </span>
            <button
              type="button"
              class="rounded-md p-0.5 text-[#8C877E] transition hover:bg-black/5 hover:text-[#1F1E1C]"
              title="新建全天待办"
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
            placeholder="全天待办..."
            class="mb-1 w-full rounded-lg border border-[#D97757]/60 bg-white px-1.5 py-0.5 text-[10px] text-[#24221F] outline-none"
            @keydown.enter.prevent="submitCreateOnDate(day.dateStr)"
            @keydown.escape="creatingDate = null"
            @blur="submitCreateOnDate(day.dateStr)"
          />

          <div class="max-h-14 space-y-0.5 overflow-y-auto">
            <div
              v-for="todo in allDayTodosOnDate(day.dateStr)"
              :key="todo.id"
              draggable="true"
              class="cursor-pointer truncate rounded-md px-1.5 py-0.5 text-[10px] font-medium"
              :class="
                todo.completed_at
                  ? 'bg-[#EFECE5] text-[#A29C92] line-through'
                  : 'bg-[#5B8A72]/16 text-[#355D49] hover:bg-[#5B8A72]/26'
              "
              @dragstart="onDragStart($event, todo)"
              @click="emit('edit', todo)"
            >
              {{ todo.title }}
            </div>
          </div>
        </div>
      </div>

      <!-- 24h Scrollable Timeline -->
      <div ref="timelineRef" class="min-h-0 flex-1 overflow-y-auto">
        <div
          class="relative grid grid-cols-[46px_repeat(7,minmax(0,1fr))]"
          :style="{ height: `${24 * HOUR_HEIGHT}px` }"
        >
          <!-- Hour Gutter -->
          <div class="relative border-r border-[#E7E3D9] bg-[#FAF9F5]/80">
            <div
              v-for="h in HOURS"
              :key="h"
              class="tabular-nums absolute right-1.5 -translate-y-1/2 text-[10px] text-[#9A948A]"
              :style="{ top: `${h * HOUR_HEIGHT}px` }"
            >
              {{ h === 0 ? '' : `${String(h).padStart(2, '0')}:00` }}
            </div>
          </div>

          <!-- 7 Day Columns -->
          <div
            v-for="day in weekDays"
            :key="day.dateStr"
            class="relative border-r border-[#EFECE5] last:border-r-0"
            :class="day.dateStr === todayStr ? 'bg-[#FDF8F5]/50' : ''"
            @mousedown.left="startSlotSelect($event, day.dateStr)"
          >
            <!-- Hour drop slots & horizontal grid lines -->
            <div
              v-for="h in HOURS"
              :key="h"
              class="border-b border-[#F0EDE6] transition-colors"
              :class="dragOverKey === `${day.dateStr}-${h}` ? 'bg-[#D97757]/12' : ''"
              :style="{ height: `${HOUR_HEIGHT}px` }"
              @dragover.prevent="dragOverKey = `${day.dateStr}-${h}`"
              @dragleave="dragOverKey = null"
              @drop.prevent="onDropTimelineHour($event, day.dateStr, h)"
            />

            <!-- Current Time Terracotta Line -->
            <div
              v-if="day.dateStr === todayStr"
              class="pointer-events-none absolute inset-x-0 z-20 flex items-center"
              :style="{ top: `${(nowMinutes / 60) * HOUR_HEIGHT}px` }"
            >
              <span class="-ml-1 h-2 w-2 rounded-full bg-[#D97757]" />
              <span class="h-[1.5px] flex-1 bg-[#D97757]/85" />
            </div>

            <!-- Drag-select preview highlight -->
            <div
              v-if="selectingSlot && selectingSlot.dateStr === day.dateStr"
              class="tabular-nums pointer-events-none absolute inset-x-1 z-10 rounded-lg border border-[#D97757] bg-[#D97757]/15 px-1.5 py-0.5 text-[10px] font-medium text-[#A94D30]"
              :style="{
                top: `${(Math.min(selectingSlot.anchorMin, selectingSlot.currentMin) / 60) * HOUR_HEIGHT}px`,
                height: `${Math.max(24, (Math.abs(selectingSlot.currentMin - selectingSlot.anchorMin) / 60) * HOUR_HEIGHT)}px`,
              }"
            >
              {{ formatMinHm(Math.min(selectingSlot.anchorMin, selectingSlot.currentMin)) }} –
              {{ formatMinHm(Math.max(selectingSlot.anchorMin, selectingSlot.currentMin)) }}
            </div>

            <!-- Positioned Timed Todos -->
            <div
              v-for="item in timedTodosOnDate(day.dateStr)"
              :key="item.todo.id"
              data-todo-block="true"
              draggable="true"
              class="absolute z-10 cursor-pointer overflow-hidden rounded-lg border border-l-[3px] px-1.5 py-1 text-[10px] leading-tight shadow-[0_1px_2px_rgba(36,34,31,0.05)] transition"
              :class="
                item.todo.completed_at
                  ? 'border-[#E2DDD2] border-l-[#B2ACA1] bg-[#F2EFE8] text-[#9A948A] line-through'
                  : item.todo.kind === 'meeting'
                    ? 'border-[#E9C8BA] border-l-[#D97757] bg-[#FDF4EF] text-[#8E3F25] hover:bg-[#FAE9E0]'
                    : 'border-[#CBE0D4] border-l-[#5B8A72] bg-[#F2F8F4] text-[#2F5542] hover:bg-[#E7F3EC]'
              "
              :style="{
                top: `${item.topPx + 1}px`,
                height: `${item.heightPx - 2}px`,
                left: `calc(${(item.colIndex / item.totalCols) * 100}% + 2px)`,
                width: `calc(${(1 / item.totalCols) * 100}% - 4px)`,
              }"
              @dragstart="onDragStart($event, item.todo)"
              @click.stop="emit('edit', item.todo)"
            >
              <div v-if="item.todo.schedule.kind === 'timed'" class="tabular-nums flex items-center gap-0.5 text-[9px] opacity-80">
                <Video v-if="item.todo.kind === 'meeting'" class="h-2.5 w-2.5 shrink-0" />
                <span>{{ formatTimeHm(item.todo.schedule.start_at) }}</span>
              </div>
              <div class="truncate font-semibold">{{ item.todo.title }}</div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Quick Timed Slot Composer Popover (Week View) -->
    <div
      v-if="slotComposer"
      class="fixed inset-0 z-50 flex items-center justify-center bg-[#1F1E1C]/30 p-4 backdrop-blur-xs"
      @click.self="slotComposer = null"
    >
      <form
        class="w-full max-w-xs space-y-3 rounded-2xl border border-[#E2DDD2] bg-[#FAF9F5] p-4 text-xs text-[#24221F] shadow-2xl"
        @submit.prevent="submitSlotComposer"
      >
        <div class="flex items-center justify-between">
          <span class="tabular-nums font-medium text-[#4F4B45]">
            {{ slotComposer.dateStr }} · {{ formatMinHm(slotComposer.startMin) }}–{{ formatMinHm(slotComposer.endMin) }}
          </span>
          <button
            type="button"
            class="rounded-md p-0.5 text-[#8C877E] hover:bg-black/5"
            @click="slotComposer = null"
          >
            <X class="h-3.5 w-3.5" />
          </button>
        </div>

        <input
          v-model="slotComposer.title"
          type="text"
          autofocus
          placeholder="输入待办或会议标题..."
          class="w-full rounded-xl border border-[#D97757]/60 bg-white px-3 py-2 text-[#24221F] outline-none"
        />

        <div class="flex items-center justify-between gap-2">
          <div class="flex rounded-xl bg-[#ECE8DF] p-0.5 text-[11px]">
            <button
              type="button"
              class="rounded-lg px-2.5 py-0.5 font-medium transition"
              :class="slotComposer.kind === 'meeting' ? 'bg-white text-[#B85838] shadow-xs' : 'text-[#6F6B63]'"
              @click="slotComposer.kind = 'meeting'"
            >
              会议
            </button>
            <button
              type="button"
              class="rounded-lg px-2.5 py-0.5 font-medium transition"
              :class="slotComposer.kind === 'task' ? 'bg-white text-[#355D49] shadow-xs' : 'text-[#6F6B63]'"
              @click="slotComposer.kind = 'task'"
            >
              任务
            </button>
          </div>

          <button
            type="submit"
            class="rounded-xl bg-[#D97757] px-3.5 py-1.5 font-medium text-white transition hover:bg-[#C56444]"
          >
            创建
          </button>
        </div>
      </form>
    </div>
  </div>
</template>
