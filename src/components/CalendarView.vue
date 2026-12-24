<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { ChevronLeft, ChevronRight, CornerDownRight, ExternalLink, Plus, Repeat, Video } from 'lucide-vue-next';
import { openExternalUrl } from '@/api/tauri';
import { currentLocale, t } from '@/i18n';
import {
  beginTodoDrag,
  clearTodoDrag,
  isLeavingContainer,
  readDraggedTodoId,
} from '@/utils/dragState';
import { getAncestorTitles } from '@/utils/todoTree';
import { expandRecurringTodosForRange } from '@/utils/recurrence';
import {
  deriveQuadrant,
  formatLocalDate,
  formatTimeHm,
  type CalendarMode,
  type CreateTodoInput,
  type Schedule,
  type Todo,
} from '@/types/domain';

const props = defineProps<{
  todos: Todo[];
  mode: CalendarMode;
}>();

const emit = defineEmits<{
  'update:mode': [mode: CalendarMode];
  openCreate: [draft: Partial<CreateTodoInput>];
  reschedule: [id: string, schedule: Schedule];
  edit: [todo: Todo];
}>();

const cursorDate = ref(new Date());
const dragOverKey = ref<string | null>(null);
const todosById = computed(() => new Map(props.todos.map((item) => [item.id, item])));

const visibleRange = computed(() => {
  if (props.mode === 'day') {
    const d = formatLocalDate(cursorDate.value);
    return { startStr: d, endStr: d };
  }
  if (props.mode === 'three_day') {
    const start = new Date(
      cursorDate.value.getFullYear(),
      cursorDate.value.getMonth(),
      cursorDate.value.getDate(),
    );
    const end = new Date(start.getFullYear(), start.getMonth(), start.getDate() + 2);
    return { startStr: formatLocalDate(start), endStr: formatLocalDate(end) };
  }
  if (props.mode === 'week') {
    const base = new Date(cursorDate.value);
    const mondayOffset = (base.getDay() + 6) % 7;
    const monday = new Date(base.getFullYear(), base.getMonth(), base.getDate() - mondayOffset);
    const sunday = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + 6);
    return { startStr: formatLocalDate(monday), endStr: formatLocalDate(sunday) };
  }
  const y = cursorDate.value.getFullYear();
  const m = cursorDate.value.getMonth();
  const firstOfMonth = new Date(y, m, 1);
  const mondayOffset = (firstOfMonth.getDay() + 6) % 7;
  const gridStart = new Date(y, m, 1 - mondayOffset);
  const gridEnd = new Date(gridStart.getFullYear(), gridStart.getMonth(), gridStart.getDate() + 41);
  return { startStr: formatLocalDate(gridStart), endStr: formatLocalDate(gridEnd) };
});

const expandedCalendar = computed(() =>
  expandRecurringTodosForRange(
    props.todos,
    visibleRange.value.startStr,
    visibleRange.value.endStr,
  ),
);

const calendarIndex = computed(() => {
  const singleDayByDate = new Map<string, Todo[]>();
  const singleDayAllDayByDate = new Map<string, Todo[]>();
  const timedByDate = new Map<string, Todo[]>();
  const multiDayAllDay: Todo[] = [];

  for (const item of expandedCalendar.value.items) {
    if (item.schedule.kind === 'none') continue;
    if (item.schedule.kind === 'all_day') {
      if (item.schedule.start_date === item.schedule.end_date) {
        const d = item.schedule.start_date;
        const singleList = singleDayByDate.get(d);
        if (singleList) singleList.push(item);
        else singleDayByDate.set(d, [item]);

        const allDayList = singleDayAllDayByDate.get(d);
        if (allDayList) allDayList.push(item);
        else singleDayAllDayByDate.set(d, [item]);
      } else {
        multiDayAllDay.push(item);
      }
    } else {
      const d = formatLocalDate(new Date(item.schedule.start_at * 1000));
      const singleList = singleDayByDate.get(d);
      if (singleList) singleList.push(item);
      else singleDayByDate.set(d, [item]);

      const timedList = timedByDate.get(d);
      if (timedList) timedList.push(item);
      else timedByDate.set(d, [item]);
    }
  }

  for (const list of singleDayByDate.values()) {
    list.sort((a, b) => {
      if (a.schedule.kind === 'all_day' && b.schedule.kind === 'timed') return -1;
      if (a.schedule.kind === 'timed' && b.schedule.kind === 'all_day') return 1;
      if (a.schedule.kind === 'timed' && b.schedule.kind === 'timed') {
        return a.schedule.start_at - b.schedule.start_at;
      }
      return a.created_at - b.created_at;
    });
  }

  for (const list of timedByDate.values()) {
    list.sort((a, b) => {
      const sa = a.schedule.kind === 'timed' ? a.schedule.start_at : 0;
      const sb = b.schedule.kind === 'timed' ? b.schedule.start_at : 0;
      return sa - sb;
    });
  }

  multiDayAllDay.sort((a, b) => {
    const sa = a.schedule.kind === 'all_day' ? a.schedule.start_date : '';
    const sb = b.schedule.kind === 'all_day' ? b.schedule.start_date : '';
    if (sa !== sb) return sa.localeCompare(sb);
    const ea = a.schedule.kind === 'all_day' ? a.schedule.end_date : '';
    const eb = b.schedule.kind === 'all_day' ? b.schedule.end_date : '';
    return eb.localeCompare(ea);
  });

  return {
    singleDayByDate,
    singleDayAllDayByDate,
    timedByDate,
    multiDayAllDay,
  };
});

const EMPTY_TODOS: Todo[] = [];

function isProjectedTodo(todo: Todo): boolean {
  return expandedCalendar.value.projectedSourceMap.has(todo.id);
}

function openCalendarTodo(todo: Todo) {
  const source = expandedCalendar.value.projectedSourceMap.get(todo.id) ?? todo;
  emit('edit', source);
}

function todoTooltip(todo: Todo, prefix?: string): string {
  const ancestors = getAncestorTitles(todosById.value, todo);
  const path = ancestors.length > 0 ? `${ancestors.join(' › ')} › ${todo.title}` : todo.title;
  return prefix ? `${prefix} ${path}` : path;
}

// Timeline state (shared by Week & Day views)
const WEEK_HOUR_HEIGHT = 48;
const DAY_HOUR_HEIGHT = 56;
const HOURS = Array.from({ length: 24 }, (_, i) => i);
const timelineRef = ref<HTMLElement | null>(null);
const nowMinutes = ref(getNowMinutes());
let nowTimer: number | null = null;

// Drag-select / click-to-create timed slot in Week & Day views
const selectingSlot = ref<{
  dateStr: string;
  anchorMin: number;
  currentMin: number;
} | null>(null);

// Drag bottom edge to resize timed block duration (15-min snap)
const resizingBlock = ref<{
  todoId: string;
  startAt: number;
  endMin: number;
} | null>(null);

const WEEKDAYS = computed(() => [
  t('calendar.w0'),
  t('calendar.w1'),
  t('calendar.w2'),
  t('calendar.w3'),
  t('calendar.w4'),
  t('calendar.w5'),
  t('calendar.w6'),
]);
const todayStr = formatLocalDate(new Date());

function getNowMinutes(): number {
  const d = new Date();
  return d.getHours() * 60 + d.getMinutes();
}

function handleCalendarKeydown(e: KeyboardEvent) {
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  const target = e.target as HTMLElement | null;
  if (
    target &&
    (target.tagName === 'INPUT' ||
      target.tagName === 'TEXTAREA' ||
      target.tagName === 'SELECT' ||
      target.isContentEditable)
  ) {
    return;
  }
  // Ignore when any modal overlay is open
  if (document.querySelector('[data-settings-dialog], .fixed.inset-0.z-50')) {
    return;
  }
  if (e.key === 'ArrowLeft') {
    e.preventDefault();
    stepPeriod(-1);
  } else if (e.key === 'ArrowRight') {
    e.preventDefault();
    stepPeriod(1);
  } else if (e.key === 't' || e.key === 'T') {
    e.preventDefault();
    goToday();
  } else if (e.key === '1' || e.key === 'm' || e.key === 'M') {
    e.preventDefault();
    emit('update:mode', 'month');
  } else if (e.key === '2' || e.key === 'w' || e.key === 'W') {
    e.preventDefault();
    emit('update:mode', 'week');
  } else if (e.key === '3') {
    e.preventDefault();
    emit('update:mode', 'three_day');
  } else if (e.key === '4' || e.key === 'd' || e.key === 'D') {
    e.preventDefault();
    emit('update:mode', 'day');
  }
}

onMounted(() => {
  nowTimer = window.setInterval(() => {
    nowMinutes.value = getNowMinutes();
  }, 60_000);
  window.addEventListener('keydown', handleCalendarKeydown);
});

onUnmounted(() => {
  if (nowTimer !== null) window.clearInterval(nowTimer);
  window.removeEventListener('keydown', handleCalendarKeydown);
});

watch(
  () => props.mode,
  async (m) => {
    if (m === 'week' || m === 'three_day' || m === 'day') {
      await nextTick();
      if (timelineRef.value) {
        const hourHeight = m === 'day' ? DAY_HOUR_HEIGHT : WEEK_HOUR_HEIGHT;
        timelineRef.value.scrollTop = 8 * hourHeight - 16;
      }
    }
  },
  { immediate: true },
);

const activeDayStr = computed(() => formatLocalDate(cursorDate.value));

const headerTitle = computed(() => {
  const d = cursorDate.value;
  if (currentLocale.value === 'en-US') {
    if (props.mode === 'day') {
      return d.toLocaleDateString('en-US', {
        weekday: 'short',
        month: 'short',
        day: 'numeric',
        year: 'numeric',
      });
    }
    if (props.mode === 'three_day') {
      const end = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 2);
      if (d.getMonth() === end.getMonth() && d.getFullYear() === end.getFullYear()) {
        const month = d.toLocaleDateString('en-US', { month: 'short' });
        return `${month} ${d.getDate()} – ${end.getDate()}, ${d.getFullYear()}`;
      }
      if (d.getFullYear() === end.getFullYear()) {
        const s = d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
        const e = end.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
        return `${s} – ${e}, ${end.getFullYear()}`;
      }
      const s = d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });
      const e = end.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });
      return `${s} – ${e}`;
    }
    return d.toLocaleDateString('en-US', { month: 'long', year: 'numeric' });
  }
  const y = d.getFullYear();
  const m = d.getMonth() + 1;
  if (props.mode === 'day') {
    const weekday = WEEKDAYS.value[(d.getDay() + 6) % 7];
    return `${y} 年 ${m} 月 ${d.getDate()} 日 · 周${weekday}`;
  }
  if (props.mode === 'three_day') {
    const end = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 2);
    const ey = end.getFullYear();
    const em = end.getMonth() + 1;
    if (y === ey && m === em) {
      return `${y} 年 ${m} 月 ${d.getDate()} – ${end.getDate()} 日`;
    }
    if (y === ey) {
      return `${y} 年 ${m} 月 ${d.getDate()} 日 – ${em} 月 ${end.getDate()} 日`;
    }
    return `${y} 年 ${m} 月 ${d.getDate()} 日 – ${ey} 年 ${em} 月 ${end.getDate()} 日`;
  }
  return `${y} 年 ${m} 月`;
});

// --- Month View with 6 week rows & continuous multi-day spanning bars ---
interface MonthCell {
  dateStr: string;
  day: number;
  inMonth: boolean;
  isWeekend: boolean;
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
    reservedLanes: number[];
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
        isWeekend: d >= 5,
      });
    }
    const weekStartStr = days[0].dateStr;
    const weekEndStr = days[6].dateStr;

    const multiDayTodos = calendarIndex.value.multiDayAllDay.filter((t) => {
      if (t.schedule.kind !== 'all_day') return false;
      return t.schedule.end_date >= weekStartStr && t.schedule.start_date <= weekEndStr;
    });

    const laneOccupied: boolean[][] = [];
    const spans: SpanBar[] = [];
    const reservedLanes = Array(7).fill(0) as number[];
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
          for (let c = colStart; c <= colEnd; c++) {
            laneOccupied[lane][c] = true;
            if (lane + 1 > reservedLanes[c]) reservedLanes[c] = lane + 1;
          }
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
      reservedLanes,
    });
  }

  return weeks;
});

function singleDayTodosOnDate(dateStr: string): Todo[] {
  return calendarIndex.value.singleDayByDate.get(dateStr) ?? EMPTY_TODOS;
}

// --- Multi-day (Week / 3-Day) & Day View Timelines ---
const multiDays = computed(() => {
  const base = new Date(cursorDate.value);
  let start: Date;
  let count: number;
  if (props.mode === 'three_day') {
    start = new Date(base.getFullYear(), base.getMonth(), base.getDate());
    count = 3;
  } else {
    const mondayOffset = (base.getDay() + 6) % 7;
    start = new Date(base.getFullYear(), base.getMonth(), base.getDate() - mondayOffset);
    count = 7;
  }
  return Array.from({ length: count }, (_, i) => {
    const d = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i);
    const weekdayIdx = (d.getDay() + 6) % 7;
    return {
      dateStr: formatLocalDate(d),
      weekday: `${t('calendar.weekPrefix')}${WEEKDAYS.value[weekdayIdx]}`,
      dayNum: `${d.getMonth() + 1}/${d.getDate()}`,
    };
  });
});

const multiDaySpans = computed(() => {
  const days = multiDays.value;
  if (days.length === 0) {
    return { spans: [] as SpanBar[], laneCount: 0, reservedLanes: [] as number[] };
  }
  const rangeStart = days[0].dateStr;
  const rangeEnd = days[days.length - 1].dateStr;

  const multiDayTodos = calendarIndex.value.multiDayAllDay.filter((item) => {
    if (item.schedule.kind !== 'all_day') return false;
    return item.schedule.end_date >= rangeStart && item.schedule.start_date <= rangeEnd;
  });

  const laneOccupied: boolean[][] = [];
  const spans: SpanBar[] = [];
  const reservedLanes = Array(days.length).fill(0) as number[];
  for (const todo of multiDayTodos) {
    if (todo.schedule.kind !== 'all_day') continue;
    const startDate = todo.schedule.start_date;
    const endDate = todo.schedule.end_date;
    const colStart =
      startDate <= rangeStart ? 0 : days.findIndex((c) => c.dateStr === startDate);
    const colEnd =
      endDate >= rangeEnd ? days.length - 1 : days.findIndex((c) => c.dateStr === endDate);
    if (colStart < 0 || colEnd < colStart) continue;

    let lane = 0;
    while (true) {
      if (!laneOccupied[lane]) laneOccupied[lane] = Array(days.length).fill(false);
      let fits = true;
      for (let c = colStart; c <= colEnd; c++) {
        if (laneOccupied[lane][c]) {
          fits = false;
          break;
        }
      }
      if (fits) {
        for (let c = colStart; c <= colEnd; c++) {
          laneOccupied[lane][c] = true;
          if (lane + 1 > reservedLanes[c]) reservedLanes[c] = lane + 1;
        }
        break;
      }
      lane++;
    }

    spans.push({
      todo,
      colStart,
      colSpan: colEnd - colStart + 1,
      lane,
      continuesLeft: startDate < rangeStart,
      continuesRight: endDate > rangeEnd,
    });
  }

  return { spans, laneCount: laneOccupied.length, reservedLanes };
});

function singleDayAllDayTodosOnDate(dateStr: string): Todo[] {
  return calendarIndex.value.singleDayAllDayByDate.get(dateStr) ?? EMPTY_TODOS;
}

const activeDayAllDayTodos = computed(() => {
  if (props.mode !== 'day') return EMPTY_TODOS;
  const dateStr = activeDayStr.value;
  const singles = calendarIndex.value.singleDayAllDayByDate.get(dateStr) ?? EMPTY_TODOS;
  const multis = calendarIndex.value.multiDayAllDay.filter(
    (t) =>
      t.schedule.kind === 'all_day' &&
      dateStr >= t.schedule.start_date &&
      dateStr <= t.schedule.end_date,
  );
  return multis.length === 0 ? singles : [...multis, ...singles];
});

interface PositionedTimedTodo {
  todo: Todo;
  startMin: number;
  topPx: number;
  heightPx: number;
  colIndex: number;
  totalCols: number;
}

function layoutTimedTodos(items: Todo[], hourHeight: number): PositionedTimedTodo[] {
  if (items.length === 0) return [];
  const blocks = items.map((todo) => {
    const s = todo.schedule as Extract<Schedule, { kind: 'timed' }>;
    const startDt = new Date(s.start_at * 1000);
    const startMin = startDt.getHours() * 60 + startDt.getMinutes();
    const durationMin =
      s.end_at !== null ? Math.max(15, Math.round((s.end_at - s.start_at) / 60)) : 30;
    const endMin = Math.min(24 * 60, startMin + durationMin);
    return { todo, startMin, endMin };
  });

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
      startMin: b.startMin,
      topPx: (b.startMin / 60) * hourHeight,
      heightPx: Math.max(26, ((b.endMin - b.startMin) / 60) * hourHeight),
      colIndex: col,
      totalCols: 1,
    });
  }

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

const baseTimedLayoutsByDate = computed(() => {
  const map = new Map<string, PositionedTimedTodo[]>();
  if (props.mode === 'month') return map;
  const hourHeight = props.mode === 'day' ? DAY_HOUR_HEIGHT : WEEK_HOUR_HEIGHT;
  const dates =
    props.mode === 'day' ? [activeDayStr.value] : multiDays.value.map((d) => d.dateStr);
  for (const dateStr of dates) {
    const items = calendarIndex.value.timedByDate.get(dateStr);
    if (items && items.length > 0) {
      map.set(dateStr, layoutTimedTodos(items, hourHeight));
    }
  }
  return map;
});

const EMPTY_POSITIONED: PositionedTimedTodo[] = [];

function timedTodosOnDate(dateStr: string, hourHeight: number): PositionedTimedTodo[] {
  const base = baseTimedLayoutsByDate.value.get(dateStr) ?? EMPTY_POSITIONED;
  const activeResize = resizingBlock.value;
  if (!activeResize || base.length === 0) return base;
  const idx = base.findIndex((item) => item.todo.id === activeResize.todoId);
  if (idx === -1) return base;
  const next = [...base];
  const target = base[idx];
  next[idx] = {
    ...target,
    heightPx: Math.max(26, ((activeResize.endMin - target.startMin) / 60) * hourHeight),
  };
  return next;
}

function formatMinHm(mins: number): string {
  const clamped = Math.max(0, Math.min(24 * 60, mins));
  const h = Math.floor(clamped / 60);
  const m = clamped % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}

function timedRangeLabel(todo: Todo): string {
  if (todo.schedule.kind !== 'timed') return '';
  const start = formatTimeHm(todo.schedule.start_at);
  if (resizingBlock.value && resizingBlock.value.todoId === todo.id) {
    return `${start} – ${formatMinHm(resizingBlock.value.endMin)}`;
  }
  return todo.schedule.end_at !== null
    ? `${start} – ${formatTimeHm(todo.schedule.end_at)}`
    : start;
}

function startResizeBlock(e: MouseEvent, todo: Todo, hourHeight: number) {
  if (todo.schedule.kind !== 'timed' || isProjectedTodo(todo)) return;
  e.stopPropagation();
  e.preventDefault();

  const startAt = todo.schedule.start_at;
  const originalEndAt = todo.schedule.end_at;
  const startDt = new Date(startAt * 1000);
  const startMin = startDt.getHours() * 60 + startDt.getMinutes();
  const initialDurMin =
    todo.schedule.end_at !== null
      ? Math.max(15, Math.round((todo.schedule.end_at - startAt) / 60))
      : 30;
  const initialEndMin = Math.min(24 * 60, startMin + initialDurMin);
  const startY = e.clientY;

  resizingBlock.value = { todoId: todo.id, startAt, endMin: initialEndMin };

  const onMove = (moveEvt: MouseEvent) => {
    if (!resizingBlock.value) return;
    const deltaMin = ((moveEvt.clientY - startY) / hourHeight) * 60;
    const snappedEnd = Math.round((initialEndMin + deltaMin) / 15) * 15;
    resizingBlock.value.endMin = Math.max(startMin + 15, Math.min(24 * 60, snappedEnd));
  };

  const onUp = () => {
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', onUp);
    const active = resizingBlock.value;
    resizingBlock.value = null;
    if (!active) return;

    const dayStart = new Date(
      startDt.getFullYear(),
      startDt.getMonth(),
      startDt.getDate(),
      0,
      0,
      0,
    );
    const nextEndAt = Math.floor(dayStart.getTime() / 1000) + active.endMin * 60;
    if (nextEndAt !== originalEndAt) {
      emit('reschedule', todo.id, {
        kind: 'timed',
        start_at: startAt,
        end_at: nextEndAt,
      });
    }
  };

  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
}

function startSlotSelect(e: MouseEvent, dateStr: string, hourHeight: number) {
  if ((e.target as HTMLElement).closest('[data-todo-block]')) return;
  const colEl = e.currentTarget as HTMLElement;
  const rect = colEl.getBoundingClientRect();
  const rawMin = ((e.clientY - rect.top) / hourHeight) * 60;
  const snapped = Math.max(0, Math.min(23 * 60 + 30, Math.floor(rawMin / 30) * 30));

  selectingSlot.value = { dateStr, anchorMin: snapped, currentMin: snapped + 60 };

  const onMove = (moveEvt: MouseEvent) => {
    if (!selectingSlot.value) return;
    const mRaw = ((moveEvt.clientY - rect.top) / hourHeight) * 60;
    const mSnap = Math.max(0, Math.min(24 * 60, Math.round(mRaw / 30) * 30));
    selectingSlot.value.currentMin = mSnap;
  };

  const onUp = () => {
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', onUp);
    if (!selectingSlot.value) return;
    const s = selectingSlot.value;
    const startMin = Math.min(s.anchorMin, s.currentMin);
    const endMin = Math.min(24 * 60, Math.max(startMin + 30, Math.max(s.anchorMin, s.currentMin)));
    selectingSlot.value = null;

    const [y, m, d] = s.dateStr.split('-').map(Number);
    const startDt = new Date(y, m - 1, d, Math.floor(startMin / 60), startMin % 60, 0);
    const endDt = new Date(y, m - 1, d, Math.floor(endMin / 60), endMin % 60, 0);
    emit('openCreate', {
      kind: 'meeting',
      schedule: {
        kind: 'timed',
        start_at: Math.floor(startDt.getTime() / 1000),
        end_at: Math.floor(endDt.getTime() / 1000),
      },
    });
  };

  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
}

// --- Shared Navigation & Drag-Drop ---
function stepPeriod(delta: number) {
  const next = new Date(cursorDate.value);
  if (props.mode === 'month') {
    next.setMonth(next.getMonth() + delta);
  } else if (props.mode === 'week') {
    next.setDate(next.getDate() + delta * 7);
  } else if (props.mode === 'three_day') {
    next.setDate(next.getDate() + delta * 3);
  } else {
    next.setDate(next.getDate() + delta);
  }
  cursorDate.value = next;
}

function goToday() {
  cursorDate.value = new Date();
}

function jumpToDayView(dateStr: string) {
  const [y, m, d] = dateStr.split('-').map(Number);
  cursorDate.value = new Date(y, m - 1, d);
  emit('update:mode', 'day');
}

function openCreateOnDate(dateStr: string) {
  emit('openCreate', {
    kind: 'task',
    schedule: { kind: 'all_day', start_date: dateStr, end_date: dateStr },
  });
}

function onDragStart(e: DragEvent, todo: Todo) {
  beginTodoDrag(e, todo.id);
}

function onDragEnd() {
  dragOverKey.value = null;
  clearTodoDrag();
}

function onTargetDragOver(e: DragEvent, key: string) {
  if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
  dragOverKey.value = key;
}

function onTargetDragLeave(e: DragEvent, key: string) {
  if (isLeavingContainer(e) && dragOverKey.value === key) {
    dragOverKey.value = null;
  }
}

function onDropDate(e: DragEvent, dateStr: string) {
  dragOverKey.value = null;
  const todoId = readDraggedTodoId(e);
  clearTodoDrag();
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
  const todoId = readDraggedTodoId(e);
  clearTodoDrag();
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
    <header class="flex items-center justify-between gap-2 px-1">
      <div class="flex min-w-0 items-center gap-2">
        <h2 class="font-editorial truncate text-base font-semibold tracking-tight text-[var(--ink-strong)]">
          {{ headerTitle }}
        </h2>
        <button
          type="button"
          class="shrink-0 rounded-lg border border-[var(--border)] bg-[var(--surface-soft)] px-2 py-0.5 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--surface)] hover:text-[var(--ink-strong)]"
          :title="`${t('calendar.today')} (T)`"
          @click="goToday"
        >
          {{ t('calendar.today') }}
        </button>
      </div>

      <div class="flex shrink-0 items-center gap-2">
        <div class="flex rounded-xl bg-[var(--recessed)] p-0.5 text-[11px]">
          <button
            type="button"
            class="rounded-lg px-2.5 py-0.5 font-medium transition"
            :class="
              mode === 'month'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            :title="`${t('calendar.month')} (1 / M)`"
            @click="emit('update:mode', 'month')"
          >
            {{ t('calendar.month') }}
          </button>
          <button
            type="button"
            class="rounded-lg px-2.5 py-0.5 font-medium transition"
            :class="
              mode === 'week'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            :title="`${t('calendar.week')} (2 / W)`"
            @click="emit('update:mode', 'week')"
          >
            {{ t('calendar.week') }}
          </button>
          <button
            type="button"
            class="rounded-lg px-2.5 py-0.5 font-medium transition"
            :class="
              mode === 'three_day'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            :title="`${t('calendar.threeDay')} (3)`"
            @click="emit('update:mode', 'three_day')"
          >
            {{ t('calendar.threeDay') }}
          </button>
          <button
            type="button"
            class="rounded-lg px-2.5 py-0.5 font-medium transition"
            :class="
              mode === 'day'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            :title="`${t('calendar.day')} (4 / D)`"
            @click="emit('update:mode', 'day')"
          >
            {{ t('calendar.day') }}
          </button>
        </div>

        <div class="flex items-center gap-0.5">
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
            title="←"
            @click="stepPeriod(-1)"
          >
            <ChevronLeft class="h-4 w-4" />
          </button>
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
            title="→"
            @click="stepPeriod(1)"
          >
            <ChevronRight class="h-4 w-4" />
          </button>
        </div>
      </div>
    </header>

    <!-- Modern Unified Month View (seamless hairline grid, no boxy cells) -->
    <div
      v-if="mode === 'month'"
      class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--surface-soft)]"
    >
      <div class="grid shrink-0 grid-cols-7 border-b border-[var(--border)] bg-[var(--surface-muted)] py-1.5 text-center text-[11px] font-medium text-[var(--ink-muted)]">
        <span
          v-for="(w, idx) in WEEKDAYS"
          :key="idx"
          :class="idx >= 5 ? 'opacity-75' : ''"
        >
          {{ t('calendar.weekPrefix') }}{{ w }}
        </span>
      </div>

      <div class="grid min-h-0 flex-1 grid-rows-6">
        <div
          v-for="(week, weekIdx) in monthWeeks"
          :key="week.key"
          class="relative grid min-h-0 grid-cols-7"
          :class="weekIdx < 5 ? 'border-b border-[var(--border-grid)]' : ''"
        >
          <!-- Seamless Day Columns -->
          <div
            v-for="(cell, colIdx) in week.days"
            :key="cell.dateStr"
            class="group flex min-h-0 min-w-0 flex-col overflow-hidden px-1.5 py-1 transition-colors"
            :class="[
              colIdx < 6 ? 'border-r border-[var(--border-grid)]' : '',
              !cell.inMonth ? 'bg-[var(--surface-muted)]/60 text-[var(--ink-faint)]' : '',
              cell.inMonth && cell.isWeekend && cell.dateStr !== todayStr ? 'bg-[var(--surface-muted)]/25' : '',
              cell.dateStr === todayStr ? 'bg-[var(--today-bg)]' : '',
              dragOverKey === cell.dateStr ? 'ring-2 ring-inset ring-[var(--accent)]' : '',
            ]"
            @dragover.prevent="onTargetDragOver($event, cell.dateStr)"
            @dragleave="onTargetDragLeave($event, cell.dateStr)"
            @drop.prevent="onDropDate($event, cell.dateStr)"
          >
            <div class="mb-0.5 flex shrink-0 items-center justify-between">
              <button
                type="button"
                class="tabular-nums flex h-5 min-w-5 items-center justify-center rounded-full px-1 text-[11px] font-medium transition hover:bg-[var(--recessed)]"
                :class="
                  cell.dateStr === todayStr
                    ? 'bg-[var(--accent)] font-semibold text-white hover:bg-[var(--accent-hover)]'
                    : cell.inMonth
                      ? 'text-[var(--ink)]'
                      : 'text-[var(--ink-faint)]'
                "
                :title="t('calendar.jumpDay')"
                @click="jumpToDayView(cell.dateStr)"
              >
                {{ cell.day }}
              </button>
              <button
                type="button"
                class="opacity-0 rounded-md p-0.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] group-hover:opacity-100"
                :title="t('calendar.addOnDay')"
                @click="openCreateOnDate(cell.dateStr)"
              >
                <Plus class="h-3 w-3" />
              </button>
            </div>

            <!-- Reserve vertical space only for multi-day bars covering this column -->
            <div
              v-if="week.reservedLanes[colIdx] > 0"
              class="shrink-0"
              :style="{ height: `${week.reservedLanes[colIdx] * 20}px` }"
            />

            <div class="no-scrollbar min-h-0 min-w-0 flex-1 space-y-0.5 overflow-x-hidden overflow-y-auto">
              <div
                v-for="todo in singleDayTodosOnDate(cell.dateStr)"
                :key="todo.id"
                :draggable="!isProjectedTodo(todo)"
                :title="todoTooltip(todo, todo.schedule.kind === 'timed' ? formatTimeHm(todo.schedule.start_at) : undefined)"
                class="flex min-w-0 cursor-pointer items-center gap-0.5 overflow-hidden rounded-md px-1 py-0.5 text-[10px] font-medium transition"
                :class="[
                  todo.completed_at
                    ? 'bg-[var(--recessed)] text-[var(--ink-muted)] line-through'
                    : todo.kind === 'meeting'
                      ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)] hover:opacity-90'
                      : 'bg-[var(--sage-soft)] text-[var(--sage-ink)] hover:opacity-90',
                  isProjectedTodo(todo) ? 'border border-dashed border-current/35 opacity-70' : '',
                ]"
                @dragstart="!isProjectedTodo(todo) && onDragStart($event, todo)"
                @dragend="onDragEnd"
                @click="openCalendarTodo(todo)"
              >
                <CornerDownRight v-if="todo.parent_id" class="h-2.5 w-2.5 shrink-0 opacity-70" />
                <Repeat v-if="todo.recurrence" class="h-2.5 w-2.5 shrink-0 opacity-75" />
                <Video v-if="todo.kind === 'meeting'" class="h-2.5 w-2.5 shrink-0" />
                <span class="min-w-0 flex-1 truncate">{{ todo.title }}</span>
                <button
                  v-if="todo.link"
                  type="button"
                  class="shrink-0 rounded p-0 opacity-75 transition hover:opacity-100"
                  :title="t('quadrant.openLink', { url: todo.link })"
                  @click.stop="openExternalUrl(todo.link)"
                >
                  <ExternalLink class="h-2.5 w-2.5" />
                </button>
              </div>
            </div>
          </div>

          <!-- Seamless Multi-day Spanning Bars Overlay -->
          <div
            v-if="week.spans.length > 0"
            class="pointer-events-none absolute inset-x-0 top-[25px] z-10"
          >
            <div
              v-for="bar in week.spans"
              :key="`${week.key}-${bar.todo.id}`"
              :draggable="!isProjectedTodo(bar.todo)"
              :title="todoTooltip(bar.todo)"
              class="pointer-events-auto absolute flex h-[18px] cursor-pointer items-center gap-1 overflow-hidden px-1.5 text-[10px] font-medium transition"
              :class="[
                bar.todo.completed_at
                  ? 'bg-[var(--recessed)] text-[var(--ink-muted)] line-through'
                  : 'bg-[var(--sage-soft)] text-[var(--sage-ink)] hover:opacity-90',
                bar.continuesLeft ? 'rounded-l-none' : 'rounded-l-md',
                bar.continuesRight ? 'rounded-r-none' : 'rounded-r-md',
                isProjectedTodo(bar.todo) ? 'border border-dashed border-current/35 opacity-70' : '',
              ]"
              :style="{
                top: `${bar.lane * 20}px`,
                left: `calc(${(bar.colStart / 7) * 100}% + ${bar.continuesLeft ? 0 : 3}px)`,
                width: `calc(${(bar.colSpan / 7) * 100}% - ${(bar.continuesLeft ? 0 : 3) + (bar.continuesRight ? 0 : 3)}px)`,
              }"
              @dragstart="!isProjectedTodo(bar.todo) && onDragStart($event, bar.todo)"
              @dragend="onDragEnd"
              @click="openCalendarTodo(bar.todo)"
            >
              <CornerDownRight v-if="bar.todo.parent_id" class="h-2.5 w-2.5 shrink-0 opacity-70" />
              <Repeat v-if="bar.todo.recurrence" class="h-2.5 w-2.5 shrink-0 opacity-75" />
              <span class="min-w-0 flex-1 truncate">{{ bar.todo.title }}</span>
              <button
                v-if="bar.todo.link"
                type="button"
                class="shrink-0 rounded p-0 opacity-75 transition hover:opacity-100"
                :title="t('quadrant.openLink', { url: bar.todo.link })"
                @click.stop="openExternalUrl(bar.todo.link)"
              >
                <ExternalLink class="h-2.5 w-2.5" />
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Multi-day View (Week & 3-Day) -->
    <div
      v-else-if="mode === 'week' || mode === 'three_day'"
      class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--surface-soft)]"
    >
      <!-- Row 1: Pure Date Header (auto-heights cleanly at any font size) -->
      <div
        class="grid shrink-0 border-b border-[var(--border-grid)] bg-[var(--surface-muted)]"
        :class="
          mode === 'three_day'
            ? 'grid-cols-[46px_repeat(3,minmax(0,1fr))]'
            : 'grid-cols-[46px_repeat(7,minmax(0,1fr))]'
        "
      >
        <div class="border-r border-[var(--border)]" />
        <div
          v-for="day in multiDays"
          :key="`hdr-${day.dateStr}`"
          class="group flex min-w-0 items-start justify-between gap-0.5 border-r border-[var(--border)] px-1.5 py-1 last:border-r-0"
          :class="day.dateStr === todayStr ? 'bg-[var(--today-bg)]' : ''"
        >
          <button
            type="button"
            class="min-w-0 text-left leading-tight transition hover:opacity-80"
            :class="day.dateStr === todayStr ? 'text-[var(--accent)]' : 'text-[var(--ink-secondary)]'"
            :title="t('calendar.jumpDay')"
            @click="jumpToDayView(day.dateStr)"
          >
            <div class="text-[10px] font-medium opacity-80">{{ day.weekday }}</div>
            <div class="tabular-nums text-[11px] font-semibold">{{ day.dayNum }}</div>
          </button>
          <button
            type="button"
            class="shrink-0 rounded-md p-0.5 text-[var(--ink-muted)] opacity-0 transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] group-hover:opacity-100"
            :title="t('calendar.addAllDay')"
            @click="openCreateOnDate(day.dateStr)"
          >
            <Plus class="h-3 w-3" />
          </button>
        </div>
      </div>

      <!-- Row 2: All-Day & Continuous Multi-Day Spanning Strip (immune to font scaling) -->
      <div
        class="relative grid shrink-0 border-b border-[var(--border)] bg-[var(--surface-muted)]"
        :class="
          mode === 'three_day'
            ? 'grid-cols-[46px_repeat(3,minmax(0,1fr))]'
            : 'grid-cols-[46px_repeat(7,minmax(0,1fr))]'
        "
      >
        <div class="flex items-center justify-center border-r border-[var(--border)] py-1 text-[10px] font-medium text-[var(--ink-muted)]">
          {{ t('calendar.allDay') }}
        </div>
        <div
          v-for="(day, colIdx) in multiDays"
          :key="day.dateStr"
          class="flex min-h-[26px] min-w-0 flex-col overflow-hidden border-r border-[var(--border)] px-1 py-1 last:border-r-0"
          :class="[
            day.dateStr === todayStr ? 'bg-[var(--today-bg)]' : '',
            dragOverKey === `allday-${day.dateStr}` ? 'ring-2 ring-inset ring-[var(--accent)]' : '',
          ]"
          @dragover.prevent="onTargetDragOver($event, `allday-${day.dateStr}`)"
          @dragleave="onTargetDragLeave($event, `allday-${day.dateStr}`)"
          @drop.prevent="onDropDate($event, day.dateStr)"
        >
          <!-- Reserve vertical space for continuous multi-day spanning bars -->
          <div
            v-if="multiDaySpans.reservedLanes[colIdx] > 0"
            class="shrink-0"
            :style="{ height: `${multiDaySpans.reservedLanes[colIdx] * 20}px` }"
          />

          <div class="no-scrollbar max-h-14 space-y-0.5 overflow-x-hidden overflow-y-auto">
            <div
              v-for="todo in singleDayAllDayTodosOnDate(day.dateStr)"
              :key="todo.id"
              :draggable="!isProjectedTodo(todo)"
              :title="todoTooltip(todo)"
              class="flex min-w-0 cursor-pointer items-center gap-0.5 overflow-hidden rounded-md px-1 py-0.5 text-[10px] font-medium"
              :class="[
                todo.completed_at
                  ? 'bg-[var(--recessed)] text-[var(--ink-muted)] line-through'
                  : 'bg-[var(--sage-soft)] text-[var(--sage-ink)]',
                isProjectedTodo(todo) ? 'border border-dashed border-current/35 opacity-70' : '',
              ]"
              @dragstart="!isProjectedTodo(todo) && onDragStart($event, todo)"
              @dragend="onDragEnd"
              @click="openCalendarTodo(todo)"
            >
              <CornerDownRight v-if="todo.parent_id" class="h-2.5 w-2.5 shrink-0 opacity-70" />
              <Repeat v-if="todo.recurrence" class="h-2.5 w-2.5 shrink-0 opacity-75" />
              <span class="min-w-0 flex-1 truncate">{{ todo.title }}</span>
              <button
                v-if="todo.link"
                type="button"
                class="shrink-0 rounded p-0 opacity-75 transition hover:opacity-100"
                :title="t('quadrant.openLink', { url: todo.link })"
                @click.stop="openExternalUrl(todo.link)"
              >
                <ExternalLink class="h-2.5 w-2.5" />
              </button>
            </div>
          </div>
        </div>

        <!-- Continuous Multi-Day Spanning Bars Overlay (anchored cleanly at top of all-day strip) -->
        <div
          v-if="multiDaySpans.spans.length > 0"
          class="pointer-events-none absolute top-[4px] right-0 left-[46px] z-10"
        >
          <div
            v-for="bar in multiDaySpans.spans"
            :key="`md-${bar.todo.id}`"
            :draggable="!isProjectedTodo(bar.todo)"
            :title="todoTooltip(bar.todo)"
            class="pointer-events-auto absolute flex h-[18px] cursor-pointer items-center gap-1 overflow-hidden px-1.5 text-[10px] font-medium transition"
            :class="[
              bar.todo.completed_at
                ? 'bg-[var(--recessed)] text-[var(--ink-muted)] line-through'
                : 'bg-[var(--sage-soft)] text-[var(--sage-ink)] hover:opacity-90',
              bar.continuesLeft ? 'rounded-l-none' : 'rounded-l-md',
              bar.continuesRight ? 'rounded-r-none' : 'rounded-r-md',
              isProjectedTodo(bar.todo) ? 'border border-dashed border-current/35 opacity-70' : '',
            ]"
            :style="{
              top: `${bar.lane * 20}px`,
              left: `calc(${(bar.colStart / multiDays.length) * 100}% + ${bar.continuesLeft ? 0 : 3}px)`,
              width: `calc(${(bar.colSpan / multiDays.length) * 100}% - ${(bar.continuesLeft ? 0 : 3) + (bar.continuesRight ? 0 : 3)}px)`,
            }"
            @dragstart="!isProjectedTodo(bar.todo) && onDragStart($event, bar.todo)"
            @dragend="onDragEnd"
            @click="openCalendarTodo(bar.todo)"
          >
            <CornerDownRight v-if="bar.todo.parent_id" class="h-2.5 w-2.5 shrink-0 opacity-70" />
            <Repeat v-if="bar.todo.recurrence" class="h-2.5 w-2.5 shrink-0 opacity-75" />
            <span class="min-w-0 flex-1 truncate">{{ bar.todo.title }}</span>
            <button
              v-if="bar.todo.link"
              type="button"
              class="shrink-0 rounded p-0 opacity-75 transition hover:opacity-100"
              :title="t('quadrant.openLink', { url: bar.todo.link })"
              @click.stop="openExternalUrl(bar.todo.link)"
            >
              <ExternalLink class="h-2.5 w-2.5" />
            </button>
          </div>
        </div>
      </div>

      <div ref="timelineRef" class="min-h-0 flex-1 overflow-y-auto">
        <div
          class="relative grid"
          :class="
            mode === 'three_day'
              ? 'grid-cols-[46px_repeat(3,minmax(0,1fr))]'
              : 'grid-cols-[46px_repeat(7,minmax(0,1fr))]'
          "
          :style="{ height: `${24 * WEEK_HOUR_HEIGHT}px` }"
        >
          <div class="relative border-r border-[var(--border)] bg-[var(--surface-muted)]/60">
            <div
              v-for="h in HOURS"
              :key="h"
              class="tabular-nums absolute right-1.5 -translate-y-1/2 text-[10px] text-[var(--ink-muted)]"
              :style="{ top: `${h * WEEK_HOUR_HEIGHT}px` }"
            >
              {{ h === 0 ? '' : `${String(h).padStart(2, '0')}:00` }}
            </div>
          </div>

          <div
            v-for="day in multiDays"
            :key="day.dateStr"
            class="relative border-r border-[var(--border-grid)] last:border-r-0"
            :class="day.dateStr === todayStr ? 'bg-[var(--today-bg)]' : ''"
            @mousedown.left="startSlotSelect($event, day.dateStr, WEEK_HOUR_HEIGHT)"
          >
            <div
              v-for="h in HOURS"
              :key="h"
              class="border-b border-[var(--border-grid)] transition-colors"
              :class="dragOverKey === `${day.dateStr}-${h}` ? 'bg-[var(--accent-soft)]' : ''"
              :style="{ height: `${WEEK_HOUR_HEIGHT}px` }"
              @dragover.prevent="onTargetDragOver($event, `${day.dateStr}-${h}`)"
              @dragleave="onTargetDragLeave($event, `${day.dateStr}-${h}`)"
              @drop.prevent="onDropTimelineHour($event, day.dateStr, h)"
            />

            <div
              v-if="day.dateStr === todayStr"
              class="pointer-events-none absolute inset-x-0 z-20 flex items-center"
              :style="{ top: `${(nowMinutes / 60) * WEEK_HOUR_HEIGHT}px` }"
            >
              <span class="-ml-1 h-2 w-2 rounded-full bg-[var(--accent)]" />
              <span class="h-[1.5px] flex-1 bg-[var(--accent)]" />
            </div>

            <div
              v-if="selectingSlot && selectingSlot.dateStr === day.dateStr"
              class="tabular-nums pointer-events-none absolute inset-x-1 z-10 rounded-lg border border-[var(--accent)] bg-[var(--accent-soft)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-ink)]"
              :style="{
                top: `${(Math.min(selectingSlot.anchorMin, selectingSlot.currentMin) / 60) * WEEK_HOUR_HEIGHT}px`,
                height: `${Math.max(24, (Math.abs(selectingSlot.currentMin - selectingSlot.anchorMin) / 60) * WEEK_HOUR_HEIGHT)}px`,
              }"
            >
              {{ formatMinHm(Math.min(selectingSlot.anchorMin, selectingSlot.currentMin)) }} –
              {{ formatMinHm(Math.max(selectingSlot.anchorMin, selectingSlot.currentMin)) }}
            </div>

            <div
              v-for="item in timedTodosOnDate(day.dateStr, WEEK_HOUR_HEIGHT)"
              :key="item.todo.id"
              data-todo-block="true"
              :draggable="!isProjectedTodo(item.todo)"
              :title="todoTooltip(item.todo, item.todo.schedule.kind === 'timed' ? formatTimeHm(item.todo.schedule.start_at) : undefined)"
              class="absolute z-10 cursor-pointer overflow-hidden rounded-lg border border-l-[3px] py-0.5 text-[10px] leading-tight shadow-[0_1px_2px_rgba(0,0,0,0.06)] transition"
              :class="[
                mode === 'three_day' ? 'px-1.5' : 'px-1',
                item.todo.completed_at
                  ? 'border-[var(--border)] border-l-[var(--ink-faint)] bg-[var(--recessed)] text-[var(--ink-muted)] line-through'
                  : item.todo.kind === 'meeting'
                    ? 'border-[var(--accent-border)] border-l-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                    : 'border-[var(--sage-border)] border-l-[var(--sage)] bg-[var(--sage-soft)] text-[var(--sage-ink)]',
                isProjectedTodo(item.todo) ? 'border-dashed opacity-70' : '',
              ]"
              :style="{
                top: `${item.topPx + 1}px`,
                height: `${item.heightPx - 2}px`,
                left: `calc(${(item.colIndex / item.totalCols) * 100}% + 2px)`,
                width: `calc(${(1 / item.totalCols) * 100}% - 4px)`,
              }"
              @dragstart="!isProjectedTodo(item.todo) && onDragStart($event, item.todo)"
              @dragend="onDragEnd"
              @click.stop="openCalendarTodo(item.todo)"
            >
              <div v-if="item.todo.schedule.kind === 'timed'" class="tabular-nums flex min-w-0 items-center justify-between gap-0.5 text-[9px] tracking-tighter opacity-85">
                <span class="flex min-w-0 items-center gap-0.5 truncate">
                  <Repeat v-if="item.todo.recurrence" class="h-2.5 w-2.5 shrink-0" />
                  <Video v-if="item.todo.kind === 'meeting'" class="h-2.5 w-2.5 shrink-0" />
                  <span class="truncate">
                    {{ mode === 'three_day' ? timedRangeLabel(item.todo) : formatTimeHm(item.todo.schedule.start_at) }}
                  </span>
                </span>
                <button
                  v-if="item.todo.link"
                  type="button"
                  class="shrink-0 rounded p-0 opacity-80 hover:opacity-100"
                  :title="t('quadrant.openLink', { url: item.todo.link })"
                  @click.stop="openExternalUrl(item.todo.link)"
                >
                  <ExternalLink class="h-2.5 w-2.5" />
                </button>
              </div>
              <div class="flex items-center gap-0.5 truncate font-semibold">
                <CornerDownRight v-if="item.todo.parent_id" class="h-2.5 w-2.5 shrink-0 opacity-70" />
                <span class="truncate">{{ item.todo.title }}</span>
              </div>
              <div
                v-if="!isProjectedTodo(item.todo)"
                class="group/resize absolute inset-x-0 bottom-0 flex h-2 cursor-ns-resize items-end justify-center pb-0.5"
                @mousedown.left.stop="startResizeBlock($event, item.todo, WEEK_HOUR_HEIGHT)"
                @click.stop
              >
                <span class="h-0.5 w-5 rounded-full bg-current opacity-0 transition group-hover/resize:opacity-60" />
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Day View (All-day strip + spacious 24h timeline with rich event cards) -->
    <div
      v-else
      class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--surface-soft)]"
    >
      <!-- All-day Strip -->
      <div
        class="flex shrink-0 items-start gap-2.5 border-b border-[var(--border)] bg-[var(--surface-muted)] px-3 py-2"
        :class="dragOverKey === `allday-${activeDayStr}` ? 'ring-2 ring-inset ring-[var(--accent)]' : ''"
        @dragover.prevent="onTargetDragOver($event, `allday-${activeDayStr}`)"
        @dragleave="onTargetDragLeave($event, `allday-${activeDayStr}`)"
        @drop.prevent="onDropDate($event, activeDayStr)"
      >
        <span class="mt-0.5 w-10 shrink-0 text-[10px] font-medium text-[var(--ink-muted)]">{{ t('calendar.allDay') }}</span>
        <div class="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
          <div
            v-for="todo in activeDayAllDayTodos"
            :key="todo.id"
            :draggable="!isProjectedTodo(todo)"
            :title="todoTooltip(todo)"
            class="flex max-w-full cursor-pointer items-center gap-1 rounded-lg px-2 py-0.5 text-[11px] font-medium transition"
            :class="[
              todo.completed_at
                ? 'bg-[var(--recessed)] text-[var(--ink-muted)] line-through'
                : 'bg-[var(--sage-soft)] text-[var(--sage-ink)] hover:opacity-90',
              isProjectedTodo(todo) ? 'border border-dashed border-current/35 opacity-70' : '',
            ]"
            @dragstart="!isProjectedTodo(todo) && onDragStart($event, todo)"
            @dragend="onDragEnd"
            @click="openCalendarTodo(todo)"
          >
            <CornerDownRight v-if="todo.parent_id" class="h-2.5 w-2.5 shrink-0 opacity-70" />
            <Repeat v-if="todo.recurrence" class="h-2.5 w-2.5 shrink-0 opacity-75" />
            <span class="truncate">{{ todo.title }}</span>
            <button
              v-if="todo.link"
              type="button"
              class="shrink-0 rounded p-0.5 opacity-80 hover:opacity-100"
              :title="t('quadrant.openLink', { url: todo.link })"
              @click.stop="openExternalUrl(todo.link)"
            >
              <ExternalLink class="h-3 w-3" />
            </button>
          </div>
          <span
            v-if="activeDayAllDayTodos.length === 0"
            class="text-[11px] text-[var(--ink-muted)]"
          >
            {{ t('calendar.noAllDay') }}
          </span>
        </div>
        <button
          type="button"
          class="flex shrink-0 items-center gap-1 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2 py-0.5 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:border-[var(--accent-border)] hover:text-[var(--ink-strong)]"
          @click="openCreateOnDate(activeDayStr)"
        >
          <Plus class="h-3 w-3" />
          <span>{{ t('calendar.allDay') }}</span>
        </button>
      </div>

      <!-- 24h Day Timeline -->
      <div ref="timelineRef" class="min-h-0 flex-1 overflow-y-auto">
        <div
          class="relative grid grid-cols-[54px_minmax(0,1fr)]"
          :style="{ height: `${24 * DAY_HOUR_HEIGHT}px` }"
        >
          <div class="relative border-r border-[var(--border)] bg-[var(--surface-muted)]/60">
            <div
              v-for="h in HOURS"
              :key="h"
              class="tabular-nums absolute right-2 -translate-y-1/2 text-[10px] text-[var(--ink-muted)]"
              :style="{ top: `${h * DAY_HOUR_HEIGHT}px` }"
            >
              {{ h === 0 ? '' : `${String(h).padStart(2, '0')}:00` }}
            </div>
          </div>

          <div
            class="relative"
            :class="activeDayStr === todayStr ? 'bg-[var(--today-bg)]/45' : ''"
            @mousedown.left="startSlotSelect($event, activeDayStr, DAY_HOUR_HEIGHT)"
          >
            <div
              v-for="h in HOURS"
              :key="h"
              class="border-b border-[var(--border-grid)] transition-colors"
              :class="dragOverKey === `${activeDayStr}-${h}` ? 'bg-[var(--accent-soft)]' : ''"
              :style="{ height: `${DAY_HOUR_HEIGHT}px` }"
              @dragover.prevent="onTargetDragOver($event, `${activeDayStr}-${h}`)"
              @dragleave="onTargetDragLeave($event, `${activeDayStr}-${h}`)"
              @drop.prevent="onDropTimelineHour($event, activeDayStr, h)"
            />

            <!-- Current Time Indicator -->
            <div
              v-if="activeDayStr === todayStr"
              class="pointer-events-none absolute inset-x-0 z-20 flex items-center"
              :style="{ top: `${(nowMinutes / 60) * DAY_HOUR_HEIGHT}px` }"
            >
              <span class="-ml-1.5 h-2.5 w-2.5 rounded-full bg-[var(--accent)]" />
              <span class="h-[1.5px] flex-1 bg-[var(--accent)]" />
            </div>

            <!-- Drag-select preview -->
            <div
              v-if="selectingSlot && selectingSlot.dateStr === activeDayStr"
              class="tabular-nums pointer-events-none absolute inset-x-2 z-10 rounded-xl border border-[var(--accent)] bg-[var(--accent-soft)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]"
              :style="{
                top: `${(Math.min(selectingSlot.anchorMin, selectingSlot.currentMin) / 60) * DAY_HOUR_HEIGHT}px`,
                height: `${Math.max(28, (Math.abs(selectingSlot.currentMin - selectingSlot.anchorMin) / 60) * DAY_HOUR_HEIGHT)}px`,
              }"
            >
              {{ formatMinHm(Math.min(selectingSlot.anchorMin, selectingSlot.currentMin)) }} –
              {{ formatMinHm(Math.max(selectingSlot.anchorMin, selectingSlot.currentMin)) }}
            </div>

            <!-- Rich Timed Event Cards -->
            <div
              v-for="item in timedTodosOnDate(activeDayStr, DAY_HOUR_HEIGHT)"
              :key="item.todo.id"
              data-todo-block="true"
              :draggable="!isProjectedTodo(item.todo)"
              :title="todoTooltip(item.todo, timedRangeLabel(item.todo))"
              class="absolute z-10 flex cursor-pointer flex-col justify-start overflow-hidden rounded-xl border border-l-[3.5px] px-2.5 py-1.5 shadow-[0_2px_6px_rgba(0,0,0,0.06)] transition hover:shadow-md"
              :class="[
                item.todo.completed_at
                  ? 'border-[var(--border)] border-l-[var(--ink-faint)] bg-[var(--recessed)] text-[var(--ink-muted)] line-through'
                  : item.todo.kind === 'meeting'
                    ? 'border-[var(--accent-border)] border-l-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                    : 'border-[var(--sage-border)] border-l-[var(--sage)] bg-[var(--sage-soft)] text-[var(--sage-ink)]',
                isProjectedTodo(item.todo) ? 'border-dashed opacity-70' : '',
              ]"
              :style="{
                top: `${item.topPx + 2}px`,
                height: `${Math.max(30, item.heightPx - 4)}px`,
                left: `calc(${(item.colIndex / item.totalCols) * 100}% + 6px)`,
                width: `calc(${(1 / item.totalCols) * 100}% - 12px)`,
              }"
              @dragstart="!isProjectedTodo(item.todo) && onDragStart($event, item.todo)"
              @dragend="onDragEnd"
              @click.stop="openCalendarTodo(item.todo)"
            >
              <div class="flex min-w-0 items-center justify-between gap-2">
                <div class="flex min-w-0 items-center gap-1.5">
                  <CornerDownRight v-if="item.todo.parent_id" class="h-3 w-3 shrink-0 opacity-70" />
                  <Repeat v-if="item.todo.recurrence" class="h-3 w-3 shrink-0 opacity-75" />
                  <Video v-if="item.todo.kind === 'meeting'" class="h-3 w-3 shrink-0" />
                  <span class="truncate text-xs font-semibold">{{ item.todo.title }}</span>
                  <span class="shrink-0 rounded bg-black/5 px-1 py-0.5 text-[9px] font-medium opacity-80">
                    {{ deriveQuadrant(item.todo) }}
                  </span>
                </div>
                <div class="flex shrink-0 items-center gap-1.5">
                  <span class="tabular-nums text-[10px] opacity-85">{{ timedRangeLabel(item.todo) }}</span>
                  <button
                    v-if="item.todo.link"
                    type="button"
                    class="rounded p-0.5 opacity-80 transition hover:bg-black/10 hover:opacity-100"
                    :title="t('quadrant.openLink', { url: item.todo.link })"
                    @click.stop="openExternalUrl(item.todo.link)"
                  >
                    <ExternalLink class="h-3 w-3" />
                  </button>
                </div>
              </div>
              <p
                v-if="item.todo.notes && item.heightPx >= 46"
                class="mt-0.5 truncate text-[10px] opacity-80"
              >
                {{ item.todo.notes }}
              </p>
              <div
                v-if="!isProjectedTodo(item.todo)"
                class="group/resize absolute inset-x-0 bottom-0 flex h-2.5 cursor-ns-resize items-end justify-center pb-0.5"
                @mousedown.left.stop="startResizeBlock($event, item.todo, DAY_HOUR_HEIGHT)"
                @click.stop
              >
                <span class="h-0.5 w-8 rounded-full bg-current opacity-0 transition group-hover/resize:opacity-60" />
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
