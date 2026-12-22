import {
  formatLocalDate,
  type RecurrenceRule,
  type Schedule,
  type Todo,
} from '@/types/domain';

function parseYmd(ymd: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(ymd);
  if (!m) return null;
  return new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), 0, 0, 0, 0);
}

function isoWeekday(d: Date): number {
  const day = d.getDay();
  return day === 0 ? 7 : day;
}

function addDays(d: Date, days: number): Date {
  const next = new Date(d.getFullYear(), d.getMonth(), d.getDate() + days);
  return next;
}

function addMonthsClamped(d: Date, months: number): Date {
  const total = d.getFullYear() * 12 + d.getMonth() + months;
  const year = Math.floor(total / 12);
  const month = ((total % 12) + 12) % 12;
  const maxDay = new Date(year, month + 1, 0).getDate();
  return new Date(year, month, Math.min(d.getDate(), maxDay));
}

export function computeNextDateStr(
  startDateStr: string,
  rule: RecurrenceRule,
): string | null {
  const start = parseYmd(startDateStr);
  if (!start) return null;
  const interval = Math.max(1, Math.floor(rule.interval || 1));

  let next: Date;
  if (rule.freq === 'daily') {
    next = addDays(start, interval);
  } else if (rule.freq === 'weekdays') {
    next = addDays(start, 1);
    while (isoWeekday(next) > 5) {
      next = addDays(next, 1);
    }
  } else if (rule.freq === 'weekly') {
    const days = [...new Set((rule.weekdays ?? []).filter((w) => w >= 1 && w <= 7))].sort(
      (a, b) => a - b,
    );
    if (days.length === 0) {
      next = addDays(start, interval * 7);
    } else {
      const curWd = isoWeekday(start);
      const later = days.find((w) => w > curWd);
      if (later !== undefined) {
        next = addDays(start, later - curWd);
      } else {
        const weekMon = addDays(start, -(curWd - 1));
        const targetMon = addDays(weekMon, interval * 7);
        next = addDays(targetMon, days[0] - 1);
      }
    }
  } else if (rule.freq === 'monthly') {
    next = addMonthsClamped(start, interval);
  } else {
    next = addMonthsClamped(start, interval * 12);
  }

  const nextStr = formatLocalDate(next);
  if (rule.until_date && nextStr > rule.until_date) {
    return null;
  }
  return nextStr;
}

export function computeNextSchedule(
  schedule: Schedule,
  rule: RecurrenceRule,
): Schedule | null {
  if (schedule.kind === 'none') return null;
  if (schedule.kind === 'all_day') {
    const start = parseYmd(schedule.start_date);
    const end = parseYmd(schedule.end_date);
    if (!start || !end) return null;
    const spanDays = Math.max(
      0,
      Math.round((end.getTime() - start.getTime()) / (24 * 60 * 60 * 1000)),
    );
    const nextStartStr = computeNextDateStr(schedule.start_date, rule);
    if (!nextStartStr) return null;
    const nextStart = parseYmd(nextStartStr)!;
    const nextEndStr = formatLocalDate(addDays(nextStart, spanDays));
    return { kind: 'all_day', start_date: nextStartStr, end_date: nextEndStr };
  }

  const startDt = new Date(schedule.start_at * 1000);
  const nextDateStr = computeNextDateStr(formatLocalDate(startDt), rule);
  if (!nextDateStr) return null;
  const nextBase = parseYmd(nextDateStr)!;
  const nextStartDt = new Date(
    nextBase.getFullYear(),
    nextBase.getMonth(),
    nextBase.getDate(),
    startDt.getHours(),
    startDt.getMinutes(),
    startDt.getSeconds(),
  );
  const nextStartAt = Math.floor(nextStartDt.getTime() / 1000);
  const nextEndAt =
    schedule.end_at !== null ? nextStartAt + (schedule.end_at - schedule.start_at) : null;
  return { kind: 'timed', start_at: nextStartAt, end_at: nextEndAt };
}

function scheduleStartDateStr(schedule: Schedule): string | null {
  if (schedule.kind === 'none') return null;
  if (schedule.kind === 'all_day') return schedule.start_date;
  return formatLocalDate(new Date(schedule.start_at * 1000));
}

export function expandRecurringTodosForRange(
  todos: Todo[],
  rangeStartStr: string,
  rangeEndStr: string,
): { items: Todo[]; projectedSourceMap: Map<string, Todo> } {
  const items: Todo[] = [...todos];
  const projectedSourceMap = new Map<string, Todo>();

  for (const todo of todos) {
    if (todo.completed_at !== null || !todo.recurrence || todo.schedule.kind === 'none') {
      continue;
    }
    let cursorSchedule: Schedule = todo.schedule;
    let count = 0;
    const MAX_OCCURRENCES = 64;
    while (count < MAX_OCCURRENCES) {
      const next = computeNextSchedule(cursorSchedule, todo.recurrence);
      if (!next) break;
      const nextDateStr = scheduleStartDateStr(next);
      if (!nextDateStr || nextDateStr > rangeEndStr) break;
      count += 1;
      cursorSchedule = next;
      if (nextDateStr >= rangeStartStr) {
        const virtualId = `${todo.id}::rec::${count}`;
        projectedSourceMap.set(virtualId, todo);
        items.push({
          ...todo,
          id: virtualId,
          schedule: next,
        });
      }
    }
  }

  return { items, projectedSourceMap };
}

export function formatRecurrenceLabel(
  rule: RecurrenceRule,
  tFn: (key: string, params?: Record<string, string | number>) => string,
): string {
  const interval = Math.max(1, rule.interval || 1);
  if (rule.freq === 'weekdays') return tFn('recurrence.weekdays');
  if (rule.freq === 'daily') {
    return interval === 1
      ? tFn('recurrence.daily')
      : tFn('recurrence.everyNDays', { n: interval });
  }
  if (rule.freq === 'weekly') {
    if (rule.weekdays && rule.weekdays.length > 0) {
      const dayLabels = [...rule.weekdays]
        .sort((a, b) => a - b)
        .map((w) => tFn(`calendar.w${w - 1}`));
      const base =
        interval === 1
          ? tFn('recurrence.weekly')
          : tFn('recurrence.everyNWeeks', { n: interval });
      return `${base} · ${dayLabels.join('/')}`;
    }
    return interval === 1
      ? tFn('recurrence.weekly')
      : tFn('recurrence.everyNWeeks', { n: interval });
  }
  if (rule.freq === 'monthly') {
    return interval === 1
      ? tFn('recurrence.monthly')
      : tFn('recurrence.everyNMonths', { n: interval });
  }
  return interval === 1
    ? tFn('recurrence.yearly')
    : tFn('recurrence.everyNYears', { n: interval });
}
