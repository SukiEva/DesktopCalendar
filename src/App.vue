<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted, onUnmounted, ref, shallowRef } from 'vue';
import { currentMonitor, getCurrentWindow } from '@tauri-apps/api/window';
import {
  Bell,
  Calendar,
  Clock,
  Droplets,
  ExternalLink,
  FileText,
  LayoutGrid,
  ListTodo,
  Lock,
  Minus,
  Monitor,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  Pin,
  PinOff,
  RefreshCw,
  Search,
  Settings,
  SlidersHorizontal,
  Sun,
  Unlock,
  Video,
  X,
} from 'lucide-vue-next';
import QuadrantView from '@/components/QuadrantView.vue';
import ListView from '@/components/ListView.vue';
import CalendarView from '@/components/CalendarView.vue';
import type { TodoModalState } from '@/components/TodoEditorModal.vue';

const TodoEditorModal = defineAsyncComponent(
  () => import('@/components/TodoEditorModal.vue'),
);
const SourcesModal = defineAsyncComponent(
  () => import('@/components/SourcesModal.vue'),
);
const ReportModal = defineAsyncComponent(
  () => import('@/components/ReportModal.vue'),
);
import {
  createTodo,
  deleteTodo,
  getSettings,
  hideToTray,
  isPecoFenceRuntime,
  isTauriRuntime,
  listSources,
  listTodos,
  onOpenSettings,
  onReminderTriggered,
  onTodosChanged,
  onWindowModeChanged,
  openExternalUrl,
  rescheduleTodos,
  saveWindowLayout,
  type ReminderNotificationPayload,
  setWindowLocked,
  setWindowMode,
  setWindowOpacity,
  toggleTodoComplete,
  updateTodo,
} from '@/api/tauri';
import {
  applyThemePreset,
  getThemePresetName,
  resolveAppearance,
  resolveThemePreset,
} from '@/themes/presets';
import {
  DEFAULT_FONT_FAMILY,
  DEFAULT_FONT_SIZE,
  applyTypography,
} from '@/themes/fonts';
import {
  getPecoFenceApi,
  pecofenceConnectionState,
} from '@/api/pecofence';
import { currentLocale, setAppLocale, t } from '@/i18n';
import {
  formatLocalDate,
  formatTimeHm,
  quadrantFlags,
  type CalendarMode,
  sourceShowsInTodos,
  type CreateTodoInput,
  type FontFamilyId,
  type Locale,
  type Quadrant,
  type Schedule,
  type SourceView,
  type ThemeMode,
  type Todo,
  type TodoKind,
  type UpdateTodoInput,
  type WindowMode,
} from '@/types/domain';

const todos = shallowRef<Todo[]>([]);
const sources = shallowRef<SourceView[]>([]);
const searchQuery = ref('');
const searchInputRef = ref<HTMLInputElement | null>(null);
const filtersOpen = ref(false);
const kindFilter = ref<'all' | TodoKind>('all');
const sourceFilter = ref<'default' | 'local' | 'all'>('default');
const refreshing = ref(false);
const todoModal = ref<TodoModalState>(null);
const sourcesOpen = ref(false);
const sourcesInitialTab = ref<'general' | 'appearance' | 'reminders' | 'sources' | 'plugins' | 'push' | 'about' | undefined>(undefined);
const reportOpen = ref(false);
const opacityPopoverOpen = ref(false);
const opacityControlRef = ref<HTMLElement | null>(null);
const postponingOverdue = ref(false);
const nowSec = ref(Math.floor(Date.now() / 1000));
let nowTickTimer: number | null = null;
const leftTab = ref<'quadrant' | 'list'>('quadrant');
const calendarMode = ref<CalendarMode>('month');
const windowMode = ref<WindowMode>('desktop');
const activeReminders = ref<ReminderNotificationPayload[]>([]);
let unlistenReminder: (() => void) | null = null;

function pushInAppReminder(payload: ReminderNotificationPayload) {
  activeReminders.value = [
    ...activeReminders.value.filter((r) => r.id !== payload.id),
    payload,
  ].slice(-3);
  const autoDismissMs = payload.kind === 'meeting' && payload.link ? 60_000 : 15_000;
  window.setTimeout(() => {
    activeReminders.value = activeReminders.value.filter((r) => r.id !== payload.id);
  }, autoDismissMs);
}

function handleReminderAction(item: ReminderNotificationPayload) {
  if (!item.link) return;
  void openExternalUrl(item.link);
  dismissReminder(item.id);
}

function dismissReminder(id: string) {
  activeReminders.value = activeReminders.value.filter((r) => r.id !== id);
}
const isMaximizedOrFullscreen = ref(false);
let unlistenResized: (() => void) | null = null;
let resizeStateTimer: number | null = null;
let opacitySaveTimer: number | null = null;

async function syncWindowFullscreenState() {
  if (!isTauriRuntime()) return;
  try {
    const win = getCurrentWindow();
    const [maximized, fullscreen] = await Promise.all([
      win.isMaximized(),
      win.isFullscreen(),
    ]);
    if (maximized || fullscreen) {
      isMaximizedOrFullscreen.value = true;
      return;
    }
    const [size, monitor] = await Promise.all([win.outerSize(), currentMonitor()]);
    if (monitor) {
      const work = monitor.workArea?.size ?? monitor.size;
      isMaximizedOrFullscreen.value =
        size.width >= work.width - 2 && size.height >= work.height - 2;
    } else {
      isMaximizedOrFullscreen.value = false;
    }
  } catch {
    isMaximizedOrFullscreen.value = false;
  }
}
const themeMode = ref<ThemeMode>('light');
const lightTheme = ref('claude-light');
const darkTheme = ref('claude-dark');
const fontFamily = ref<FontFamilyId>(DEFAULT_FONT_FAMILY);
const fontSize = ref<number>(DEFAULT_FONT_SIZE);
const locked = ref(false);
const opacity = ref(0.94);
const leftCollapsed = ref(false);
const rightCollapsed = ref(false);
const splitRatio = ref(0.46);

let unlistenTodos: (() => void) | null = null;
let unlistenWindowMode: (() => void) | null = null;
let unlistenOpenSettings: (() => void) | null = null;
let mediaQuery: MediaQueryList | null = null;

function applyCurrentTheme() {
  applyThemePreset(themeMode.value, lightTheme.value, darkTheme.value);
}

function handleSystemThemeChange() {
  if (themeMode.value === 'system') {
    applyCurrentTheme();
  }
}

const sourceVisibilityMap = computed(() => {
  const map = new Map<string, boolean>();
  for (const s of sources.value) {
    map.set(s.id, sourceShowsInTodos(s));
  }
  return map;
});

const hasActiveFilters = computed(
  () => kindFilter.value !== 'all' || sourceFilter.value !== 'default',
);

const filteredTodos = computed(() => {
  const base = todos.value.filter((todo) => {
    if (sourceFilter.value === 'local' && todo.source_id !== null) return false;
    if (sourceFilter.value === 'default' && todo.source_id !== null) {
      const visible = sourceVisibilityMap.value.get(todo.source_id);
      if (visible === false) return false;
    }
    if (kindFilter.value !== 'all' && todo.kind !== kindFilter.value) return false;
    return true;
  });

  const q = searchQuery.value.trim().toLowerCase();
  if (!q) return base;

  const byId = new Map(base.map((t) => [t.id, t]));
  const includedIds = new Set<string>();
  for (const todo of base) {
    const inTitle = todo.title.toLowerCase().includes(q);
    const inNotes = todo.notes.toLowerCase().includes(q);
    if (inTitle || inNotes) {
      includedIds.add(todo.id);
      let cursor = todo.parent_id;
      while (cursor && !includedIds.has(cursor)) {
        const parent = byId.get(cursor);
        if (!parent) break;
        includedIds.add(parent.id);
        cursor = parent.parent_id;
      }
    }
  }
  return base.filter((t) => includedIds.has(t.id));
});

function openSettingsModal(tab?: 'general' | 'appearance' | 'reminders' | 'sources' | 'plugins' | 'push' | 'about') {
  sourcesInitialTab.value = tab;
  sourcesOpen.value = true;
}

const nextMeetingInfo = computed(() => {
  const now = nowSec.value;
  const todayStr = formatLocalDate(new Date(now * 1000));
  const candidates = todos.value
    .filter((item) => {
      if (item.kind !== 'meeting' || item.completed_at !== null) return false;
      if (item.schedule.kind !== 'timed') return false;
      const startDateStr = formatLocalDate(new Date(item.schedule.start_at * 1000));
      if (startDateStr !== todayStr) return false;
      const effectiveEnd = item.schedule.end_at ?? item.schedule.start_at + 1800;
      return effectiveEnd > now;
    })
    .sort((a, b) => {
      const sa = a.schedule.kind === 'timed' ? a.schedule.start_at : 0;
      const sb = b.schedule.kind === 'timed' ? b.schedule.start_at : 0;
      return sa - sb;
    });

  const target = candidates[0];
  if (!target || target.schedule.kind !== 'timed') return null;
  const startAt = target.schedule.start_at;
  const inProgress = startAt <= now;
  const diffMins = Math.max(1, Math.ceil((startAt - now) / 60));
  let countdown = '';
  if (inProgress) {
    countdown = t('app.meetingInProgress');
  } else if (diffMins < 60) {
    countdown = t('app.meetingInMinutes', { min: diffMins });
  } else {
    const h = Math.floor(diffMins / 60);
    const m = diffMins % 60;
    countdown = m > 0 ? t('app.meetingInHoursMin', { h, m }) : t('app.meetingInHours', { h });
  }
  return {
    todo: target,
    timeLabel: formatTimeHm(startAt),
    inProgress,
    countdown,
  };
});

const overdueTasks = computed(() => {
  const nowDt = new Date(nowSec.value * 1000);
  const todayStr = formatLocalDate(nowDt);
  const todayStartSec = Math.floor(
    new Date(nowDt.getFullYear(), nowDt.getMonth(), nowDt.getDate(), 0, 0, 0).getTime() / 1000,
  );
  return filteredTodos.value.filter((item) => {
    if (item.kind !== 'task' || item.completed_at !== null) return false;
    if (item.schedule.kind === 'all_day') {
      return item.schedule.end_date < todayStr;
    }
    if (item.schedule.kind === 'timed') {
      return item.schedule.start_at < todayStartSec;
    }
    return false;
  });
});

async function handlePostponeOverdueToToday() {
  if (postponingOverdue.value || overdueTasks.value.length === 0) return;
  postponingOverdue.value = true;
  try {
    const nowDt = new Date();
    const todayStr = formatLocalDate(nowDt);
    const list = [...overdueTasks.value];
    const batch: Array<{ id: string; schedule: Schedule }> = [];
    for (const item of list) {
      if (item.schedule.kind === 'all_day') {
        const oldStart = new Date(`${item.schedule.start_date}T00:00:00`);
        const oldEnd = new Date(`${item.schedule.end_date}T00:00:00`);
        const spanDays = Math.max(
          0,
          Math.round((oldEnd.getTime() - oldStart.getTime()) / 86_400_000),
        );
        const nextEnd = new Date(nowDt.getFullYear(), nowDt.getMonth(), nowDt.getDate() + spanDays);
        batch.push({
          id: item.id,
          schedule: {
            kind: 'all_day',
            start_date: todayStr,
            end_date: formatLocalDate(nextEnd),
          },
        });
      } else if (item.schedule.kind === 'timed') {
        const oldStart = new Date(item.schedule.start_at * 1000);
        const nextStart = new Date(
          nowDt.getFullYear(),
          nowDt.getMonth(),
          nowDt.getDate(),
          oldStart.getHours(),
          oldStart.getMinutes(),
          0,
        );
        const nextStartSec = Math.floor(nextStart.getTime() / 1000);
        const duration =
          item.schedule.end_at !== null ? item.schedule.end_at - item.schedule.start_at : null;
        batch.push({
          id: item.id,
          schedule: {
            kind: 'timed',
            start_at: nextStartSec,
            end_at: duration !== null ? nextStartSec + duration : null,
          },
        });
      }
    }
    if (batch.length > 0) {
      await rescheduleTodos(batch);
      if (!isTauriRuntime()) {
        await refreshTodos(false);
      }
    }
  } finally {
    postponingOverdue.value = false;
  }
}

function handleOutsideOpacityClick(e: MouseEvent) {
  if (!opacityPopoverOpen.value) return;
  if (opacityControlRef.value && !opacityControlRef.value.contains(e.target as Node)) {
    opacityPopoverOpen.value = false;
  }
}

function resetFilters() {
  kindFilter.value = 'all';
  sourceFilter.value = 'default';
}

function handleGlobalKeydown(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    if (leftCollapsed.value) leftCollapsed.value = false;
    searchInputRef.value?.focus();
    searchInputRef.value?.select();
  }
}

let refreshInFlight: Promise<void> | null = null;
let refreshQueued = false;
let refreshQueuedWithSources = false;

async function refreshTodos(includeSources = true) {
  if (refreshInFlight) {
    refreshQueued = true;
    if (includeSources) refreshQueuedWithSources = true;
    return refreshInFlight;
  }
  const run = async (withSources: boolean) => {
    if (withSources) {
      const [todoList, sourceList] = await Promise.all([listTodos(true), listSources()]);
      todos.value = todoList;
      sources.value = sourceList;
    } else {
      todos.value = await listTodos(true);
    }
  };
  refreshInFlight = (async () => {
    try {
      await run(includeSources);
      while (refreshQueued) {
        const nextWithSources = refreshQueuedWithSources;
        refreshQueued = false;
        refreshQueuedWithSources = false;
        await run(nextWithSources);
      }
    } finally {
      refreshInFlight = null;
    }
  })();
  return refreshInFlight;
}

async function handleManualRefresh() {
  if (refreshing.value) return;
  refreshing.value = true;
  try {
    await Promise.all([
      refreshTodos(),
      new Promise((resolve) => window.setTimeout(resolve, 260)),
    ]);
  } finally {
    refreshing.value = false;
  }
}

const inPecoFence = isPecoFenceRuntime();

async function hydrateFromBackend() {
  try {
    const settings = await getSettings();
    windowMode.value = settings.window.mode;
    if (!inPecoFence) {
      themeMode.value = settings.window.theme_mode ?? 'light';
      setAppLocale(settings.window.locale ?? 'zh-CN');
    }
    lightTheme.value = settings.window.light_theme ?? 'claude-light';
    darkTheme.value = settings.window.dark_theme ?? 'claude-dark';
    fontFamily.value = settings.window.font_family ?? DEFAULT_FONT_FAMILY;
    fontSize.value = settings.window.font_size ?? DEFAULT_FONT_SIZE;
    applyCurrentTheme();
    applyTypography(fontFamily.value, fontSize.value);

    locked.value = settings.window.locked;
    opacity.value = inPecoFence ? 0.68 : settings.window.opacity;
    document.documentElement.style.setProperty('--bg-alpha', String(opacity.value));
    splitRatio.value = settings.window.split_ratio;
    leftCollapsed.value = settings.window.left_collapsed;
    rightCollapsed.value = settings.window.right_collapsed;
    leftTab.value = settings.window.left_tab;
    calendarMode.value = settings.window.calendar_view;

    await refreshTodos(true);
  } catch {
    // In PecoFence mode, pecofenceConnectionState handles missing_token / offline UI
  }
}

onMounted(async () => {
  if (inPecoFence) {
    const pf = getPecoFenceApi();
    if (pf) {
      themeMode.value = pf.theme === 'dark' ? 'dark' : 'light';
      setAppLocale(pf.lang?.startsWith('zh') ? 'zh-CN' : 'en-US');
      opacity.value = 0.68;
      document.documentElement.style.setProperty('--bg-alpha', String(opacity.value));
      applyCurrentTheme();
      pf.on('theme', (next) => {
        if (next === 'dark' || next === 'light') {
          themeMode.value = next;
          applyCurrentTheme();
        }
      });
      pf.on('lang', (next) => {
        if (typeof next === 'string') {
          setAppLocale(next.startsWith('zh') ? 'zh-CN' : 'en-US');
        }
      });
    }
  }

  await hydrateFromBackend();

  mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
  mediaQuery.addEventListener('change', handleSystemThemeChange);
  nowTickTimer = window.setInterval(() => {
    nowSec.value = Math.floor(Date.now() / 1000);
  }, 30_000);
  window.addEventListener('keydown', handleGlobalKeydown);
  window.addEventListener('mousedown', handleOutsideOpacityClick);

  unlistenTodos = await onTodosChanged(() => {
    void refreshTodos(false);
  });
  unlistenWindowMode = await onWindowModeChanged((mode) => {
    windowMode.value = mode;
  });
  unlistenOpenSettings = await onOpenSettings(() => {
    sourcesOpen.value = true;
  });
  unlistenReminder = await onReminderTriggered((payload) => {
    pushInAppReminder(payload);
  });

  await syncWindowFullscreenState();
  if (isTauriRuntime()) {
    unlistenResized = await getCurrentWindow().onResized(() => {
      if (resizeStateTimer !== null) window.clearTimeout(resizeStateTimer);
      resizeStateTimer = window.setTimeout(() => {
        resizeStateTimer = null;
        void syncWindowFullscreenState();
      }, 150);
    });
  }
});

onUnmounted(() => {
  unlistenTodos?.();
  unlistenWindowMode?.();
  unlistenOpenSettings?.();
  unlistenReminder?.();
  unlistenResized?.();
  mediaQuery?.removeEventListener('change', handleSystemThemeChange);
  if (nowTickTimer !== null) window.clearInterval(nowTickTimer);
  if (resizeStateTimer !== null) window.clearTimeout(resizeStateTimer);
  if (opacitySaveTimer !== null) window.clearTimeout(opacitySaveTimer);
  window.removeEventListener('keydown', handleGlobalKeydown);
  window.removeEventListener('mousedown', handleOutsideOpacityClick);
});

function selectThemeMode(next: ThemeMode) {
  themeMode.value = next;
  applyCurrentTheme();
  void saveWindowLayout({ theme_mode: next });
}

function selectLightTheme(id: string) {
  lightTheme.value = id;
  if (resolveAppearance(themeMode.value) !== 'light') {
    themeMode.value = 'light';
  }
  applyCurrentTheme();
  void saveWindowLayout({ light_theme: id, theme_mode: themeMode.value });
}

function selectDarkTheme(id: string) {
  darkTheme.value = id;
  if (resolveAppearance(themeMode.value) !== 'dark') {
    themeMode.value = 'dark';
  }
  applyCurrentTheme();
  void saveWindowLayout({ dark_theme: id, theme_mode: themeMode.value });
}

function selectLocale(next: Locale) {
  setAppLocale(next);
  void saveWindowLayout({ locale: next });
}

function selectFontFamily(next: FontFamilyId) {
  fontFamily.value = next;
  applyTypography(next, fontSize.value);
  void saveWindowLayout({ font_family: next });
}

function selectFontSize(next: number) {
  fontSize.value = next;
  applyTypography(fontFamily.value, next);
  void saveWindowLayout({ font_size: next });
}

function toggleLightDark() {
  const current = resolveAppearance(themeMode.value);
  selectThemeMode(current === 'light' ? 'dark' : 'light');
}

function themeButtonTitle(): string {
  const active = resolveThemePreset(themeMode.value, lightTheme.value, darkTheme.value);
  const modeText =
    themeMode.value === 'system'
      ? t('app.themeSystem')
      : themeMode.value === 'light'
        ? t('app.themeLight')
        : t('app.themeDark');
  const nextText = active.group === 'light' ? t('app.themeDark') : t('app.themeLight');
  return t('app.themeToggleTitle', {
    mode: modeText,
    name: getThemePresetName(active, currentLocale.value),
    next: nextText,
  });
}

async function handleCreate(input: CreateTodoInput) {
  await createTodo(input);
  todoModal.value = null;
  if (!isTauriRuntime()) await refreshTodos(false);
}

function openCreateModal(draft: Partial<CreateTodoInput>) {
  todoModal.value = { mode: 'create', draft };
}

function openEditModal(todo: Todo) {
  todoModal.value = { mode: 'edit', todo };
}

async function handleToggleComplete(id: string, completed: boolean) {
  await toggleTodoComplete(id, completed);
  if (!isTauriRuntime()) await refreshTodos(false);
}

async function handleMoveQuadrant(id: string, q: Quadrant) {
  const flags = quadrantFlags(q);
  await updateTodo({ id, important: flags.important, urgent: flags.urgent });
  if (!isTauriRuntime()) await refreshTodos(false);
}

async function handleReschedule(id: string, schedule: Schedule) {
  await updateTodo({ id, schedule });
  if (!isTauriRuntime()) await refreshTodos(false);
}

async function handleDelete(id: string) {
  await deleteTodo(id);
  if (todoModal.value?.mode === 'edit' && todoModal.value.todo.id === id) {
    todoModal.value = null;
  }
  if (!isTauriRuntime()) await refreshTodos(false);
}

async function handleSaveTodo(input: UpdateTodoInput) {
  await updateTodo(input);
  todoModal.value = null;
  if (!isTauriRuntime()) await refreshTodos(false);
}

async function handleToggleWindowMode() {
  const next: WindowMode = windowMode.value === 'desktop' ? 'floating' : 'desktop';
  windowMode.value = await setWindowMode(next);
}

async function handleToggleLocked() {
  locked.value = !locked.value;
  await setWindowLocked(locked.value);
}

function handleOpacityInput(e: Event) {
  const val = Number((e.target as HTMLInputElement).value);
  opacity.value = val;
  document.documentElement.style.setProperty('--bg-alpha', String(val));
  if (opacitySaveTimer !== null) window.clearTimeout(opacitySaveTimer);
  opacitySaveTimer = window.setTimeout(() => {
    opacitySaveTimer = null;
    void setWindowOpacity(val);
  }, 200);
}

function handleOpacityCommit(e: Event) {
  const val = Number((e.target as HTMLInputElement).value);
  if (opacitySaveTimer !== null) {
    window.clearTimeout(opacitySaveTimer);
    opacitySaveTimer = null;
  }
  void setWindowOpacity(val);
}

function startResize(e: MouseEvent) {
  const container = (e.currentTarget as HTMLElement).parentElement;
  if (!container) return;
  const rect = container.getBoundingClientRect();

  const onMove = (moveEvt: MouseEvent) => {
    const ratio = (moveEvt.clientX - rect.left) / rect.width;
    splitRatio.value = Math.min(0.72, Math.max(0.28, ratio));
  };
  const onUp = () => {
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', onUp);
    void saveWindowLayout({ split_ratio: splitRatio.value });
  };
  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
}

function selectLeftTab(tab: 'quadrant' | 'list') {
  leftTab.value = tab;
  leftCollapsed.value = false;
  void saveWindowLayout({ left_tab: tab, left_collapsed: false });
}

function selectCalendarMode(mode: CalendarMode) {
  calendarMode.value = mode;
  void saveWindowLayout({ calendar_view: mode });
}

function toggleLeftCollapse() {
  leftCollapsed.value = !leftCollapsed.value;
  if (leftCollapsed.value && rightCollapsed.value) rightCollapsed.value = false;
  void saveWindowLayout({
    left_collapsed: leftCollapsed.value,
    right_collapsed: rightCollapsed.value,
  });
}

function toggleRightCollapse() {
  rightCollapsed.value = !rightCollapsed.value;
  if (leftCollapsed.value && rightCollapsed.value) leftCollapsed.value = false;
  void saveWindowLayout({
    left_collapsed: leftCollapsed.value,
    right_collapsed: rightCollapsed.value,
  });
}
</script>

<template>
  <div class="relative h-full w-full bg-transparent">
    <div
      class="flex h-full w-full flex-col overflow-hidden text-[var(--ink)] transition-colors"
      :class="
        isMaximizedOrFullscreen
          ? 'rounded-none border-0'
          : 'rounded-2xl border border-[var(--border-strong)]'
      "
      :style="{
        backgroundColor: `rgba(var(--bg-rgb), ${opacity})`,
        textShadow: opacity < 0.72 ? 'var(--glass-text-shadow)' : 'none',
      }"
    >
    <!-- Claude-inspired Warm Minimal Top Bar -->
    <header
      class="flex h-12 shrink-0 items-center justify-between border-b border-[var(--border)] px-4"
      :data-tauri-drag-region="locked ? undefined : true"
    >
      <div class="flex items-center gap-3">
        <div class="flex items-center gap-2">
          <div class="flex h-6 w-6 items-center justify-center rounded-lg bg-[var(--accent-soft)] text-[var(--accent)]">
            <Calendar class="h-3.5 w-3.5" />
          </div>
          <span class="font-editorial text-[15px] font-semibold tracking-tight text-[var(--ink-strong)]">
            {{ t('app.name') }}
          </span>
        </div>

        <div class="flex rounded-xl bg-[var(--recessed)] p-0.5 text-xs">
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-[10px] px-2.5 py-1 font-medium transition"
            :class="
              leftTab === 'quadrant'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            @click="selectLeftTab('quadrant')"
          >
            <LayoutGrid class="h-3.5 w-3.5" />
            <span>{{ t('app.quadrant') }}</span>
          </button>
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-[10px] px-2.5 py-1 font-medium transition"
            :class="
              leftTab === 'list'
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            @click="selectLeftTab('list')"
          >
            <ListTodo class="h-3.5 w-3.5" />
            <span>{{ t('app.list') }}</span>
          </button>
        </div>

        <!-- Next Meeting Countdown Pill -->
        <div
          v-if="nextMeetingInfo"
          class="hidden max-w-[280px] items-center gap-1.5 rounded-xl border border-[var(--accent-border)] bg-[var(--accent-soft)] px-2.5 py-1 text-[11px] text-[var(--accent-ink)] md:flex"
        >
          <button
            type="button"
            class="flex min-w-0 flex-1 items-center gap-1.5 text-left transition hover:opacity-85"
            :title="`${nextMeetingInfo.timeLabel} ${nextMeetingInfo.todo.title} · ${nextMeetingInfo.countdown}`"
            @click="openEditModal(nextMeetingInfo.todo)"
          >
            <Video class="h-3 w-3 shrink-0 text-[var(--accent)]" />
            <span class="tabular-nums shrink-0 font-semibold">
              {{ nextMeetingInfo.inProgress ? nextMeetingInfo.countdown : nextMeetingInfo.timeLabel }}
            </span>
            <span class="min-w-0 flex-1 truncate font-medium">
              {{ nextMeetingInfo.todo.title }}
            </span>
            <span
              v-if="!nextMeetingInfo.inProgress"
              class="tabular-nums shrink-0 opacity-80"
            >
              · {{ nextMeetingInfo.countdown }}
            </span>
          </button>
          <button
            v-if="nextMeetingInfo.todo.link"
            type="button"
            class="shrink-0 rounded-md bg-[var(--accent)] px-1.5 py-0.5 text-[10px] font-medium text-white transition hover:bg-[var(--accent-hover)]"
            :title="t('reminder.joinMeeting')"
            @click.stop="openExternalUrl(nextMeetingInfo.todo.link)"
          >
            {{ t('app.joinShort') }}
          </button>
        </div>
      </div>

      <div class="flex items-center gap-1.5 text-xs text-[var(--ink-muted)]">
        <!-- Compact Opacity Popover Trigger -->
        <div v-if="!inPecoFence" ref="opacityControlRef" class="relative">
          <button
            type="button"
            class="flex items-center gap-1 rounded-lg px-1.5 py-1.5 text-[11px] transition"
            :class="
              opacityPopoverOpen
                ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                : 'text-[var(--ink-secondary)] hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]'
            "
            :title="t('app.opacityTitle', { pct: Math.round(opacity * 100) })"
            @click="opacityPopoverOpen = !opacityPopoverOpen"
          >
            <Droplets class="h-3.5 w-3.5" />
            <span class="tabular-nums hidden text-[10px] font-medium sm:inline">{{ Math.round(opacity * 100) }}%</span>
          </button>

          <Transition name="popover-pop">
            <div
              v-if="opacityPopoverOpen"
              class="absolute top-full right-0 z-40 mt-1.5 flex w-44 items-center gap-2.5 rounded-xl border border-[var(--border-strong)] bg-[var(--surface)] px-3 py-2.5 shadow-xl"
            >
              <span class="shrink-0 text-[11px] font-medium text-[var(--ink-secondary)]">{{ t('app.opacity') }}</span>
              <input
                type="range"
                min="0.2"
                max="1"
                step="0.02"
                :value="opacity"
                class="h-1 flex-1 cursor-pointer accent-[var(--accent)]"
                @input="handleOpacityInput"
                @change="handleOpacityCommit"
              />
              <span class="tabular-nums w-8 shrink-0 text-right text-[10px] font-medium text-[var(--ink-muted)]">
                {{ Math.round(opacity * 100) }}%
              </span>
            </div>
          </Transition>
        </div>

        <button
          type="button"
          class="rounded-lg p-1.5 text-[var(--ink-secondary)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
          :title="t('app.refreshTitle')"
          :disabled="refreshing"
          @click="handleManualRefresh"
        >
          <RefreshCw class="h-3.5 w-3.5" :class="refreshing ? 'animate-spin text-[var(--accent)]' : ''" />
        </button>

        <button
          type="button"
          class="rounded-lg p-1.5 text-[var(--ink-secondary)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
          :title="themeButtonTitle()"
          @click="toggleLightDark"
        >
          <Monitor v-if="themeMode === 'system'" class="h-3.5 w-3.5 text-[var(--accent)]" />
          <Sun v-else-if="themeMode === 'light'" class="h-3.5 w-3.5 text-[var(--accent)]" />
          <Moon v-else class="h-3.5 w-3.5 text-[var(--accent)]" />
        </button>

        <button
          type="button"
          class="rounded-lg p-1.5 text-[var(--ink-secondary)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
          :title="t('report.title')"
          @click="reportOpen = true"
        >
          <FileText class="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          class="rounded-lg p-1.5 text-[var(--ink-secondary)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
          :title="t('app.settingsTitle')"
          @click="openSettingsModal()"
        >
          <Settings class="h-3.5 w-3.5" />
        </button>

        <button
          v-if="!inPecoFence"
          type="button"
          class="rounded-lg p-1.5 transition"
          :class="
            windowMode === 'desktop'
              ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
              : 'text-[var(--ink-secondary)] hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]'
          "
          :title="windowMode === 'desktop' ? t('app.modeDesktopTitle') : t('app.modeFloatingTitle')"
          @click="handleToggleWindowMode"
        >
          <Pin v-if="windowMode === 'desktop'" class="h-3.5 w-3.5" />
          <PinOff v-else class="h-3.5 w-3.5" />
        </button>

        <button
          v-if="!inPecoFence"
          type="button"
          class="rounded-lg p-1.5 transition"
          :class="
            locked
              ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
              : 'text-[var(--ink-muted)] hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]'
          "
          :title="locked ? t('app.unlockTitle') : t('app.lockTitle')"
          @click="handleToggleLocked"
        >
          <Lock v-if="locked" class="h-3.5 w-3.5" />
          <Unlock v-else class="h-3.5 w-3.5" />
        </button>

        <div class="flex items-center gap-0.5 border-l border-[var(--border)] pl-1.5">
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
            :title="leftCollapsed ? t('app.expandLeft') : t('app.collapseLeft')"
            @click="toggleLeftCollapse"
          >
            <PanelLeftOpen v-if="leftCollapsed" class="h-3.5 w-3.5" />
            <PanelLeftClose v-else class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
            :title="rightCollapsed ? t('app.expandRight') : t('app.collapseRight')"
            @click="toggleRightCollapse"
          >
            <PanelRightOpen v-if="rightCollapsed" class="h-3.5 w-3.5" />
            <PanelRightClose v-else class="h-3.5 w-3.5" />
          </button>
        </div>

        <div
          v-if="!inPecoFence && isTauriRuntime()"
          class="flex items-center border-l border-[var(--border)] pl-1.5"
        >
          <button
            type="button"
            class="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
            :title="t('app.hideToTrayTitle')"
            @click="hideToTray()"
          >
            <Minus class="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </header>

    <!-- Main Split Pane -->
    <main class="flex min-h-0 flex-1 overflow-hidden p-3.5">
      <div
        v-if="!leftCollapsed"
        class="flex min-h-0 min-w-0 flex-col gap-2 overflow-hidden"
        :style="{ width: rightCollapsed ? '100%' : `${splitRatio * 100}%` }"
      >
        <!-- Compact Search & Filter Bar -->
        <div class="shrink-0 space-y-1.5">
          <div class="flex items-center gap-1.5">
            <div class="relative flex-1">
              <Search class="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--ink-muted)]" />
              <input
                ref="searchInputRef"
                v-model="searchQuery"
                type="text"
                :placeholder="t('filter.searchPlaceholder')"
                class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface-soft)] py-1.5 pr-7 pl-8 text-xs text-[var(--ink)] placeholder-[var(--ink-faint)] outline-none transition focus:border-[var(--accent)] focus:bg-[var(--surface)]"
              />
              <button
                v-if="searchQuery"
                type="button"
                class="absolute top-1/2 right-2 -translate-y-1/2 rounded p-0.5 text-[var(--ink-muted)] transition hover:text-[var(--ink-strong)]"
                :title="t('filter.clearSearch')"
                @click="searchQuery = ''"
              >
                <X class="h-3 w-3" />
              </button>
            </div>

            <button
              type="button"
              class="relative flex shrink-0 items-center gap-1 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition"
              :class="
                filtersOpen || hasActiveFilters
                  ? 'border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                  : 'border-[var(--border)] bg-[var(--surface-soft)] text-[var(--ink-secondary)] hover:bg-[var(--surface)] hover:text-[var(--ink-strong)]'
              "
              @click="filtersOpen = !filtersOpen"
            >
              <SlidersHorizontal class="h-3.5 w-3.5" />
              <span>{{ t('filter.toggleFilters') }}</span>
              <span
                v-if="hasActiveFilters"
                class="h-1.5 w-1.5 rounded-full bg-[var(--accent)]"
              />
            </button>
          </div>

          <!-- Collapsible Filter Pills -->
          <div
            v-if="filtersOpen"
            class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface-soft)] px-2.5 py-1.5 text-[11px]"
          >
            <div class="flex flex-wrap items-center gap-1.5">
              <div class="flex rounded-xl bg-[var(--recessed)] p-0.5">
                <button
                  type="button"
                  class="rounded-lg px-2 py-0.5 font-medium transition"
                  :class="kindFilter === 'all' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]' : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'"
                  @click="kindFilter = 'all'"
                >
                  {{ t('filter.kindAll') }}
                </button>
                <button
                  type="button"
                  class="rounded-lg px-2 py-0.5 font-medium transition"
                  :class="kindFilter === 'task' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]' : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'"
                  @click="kindFilter = 'task'"
                >
                  {{ t('filter.kindTask') }}
                </button>
                <button
                  type="button"
                  class="rounded-lg px-2 py-0.5 font-medium transition"
                  :class="kindFilter === 'meeting' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]' : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'"
                  @click="kindFilter = 'meeting'"
                >
                  {{ t('filter.kindMeeting') }}
                </button>
              </div>

              <div class="flex rounded-xl bg-[var(--recessed)] p-0.5">
                <button
                  type="button"
                  class="rounded-lg px-2 py-0.5 font-medium transition"
                  :class="sourceFilter === 'default' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]' : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'"
                  @click="sourceFilter = 'default'"
                >
                  {{ t('filter.sourceDefault') }}
                </button>
                <button
                  type="button"
                  class="rounded-lg px-2 py-0.5 font-medium transition"
                  :class="sourceFilter === 'local' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]' : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'"
                  @click="sourceFilter = 'local'"
                >
                  {{ t('filter.sourceLocal') }}
                </button>
                <button
                  type="button"
                  class="rounded-lg px-2 py-0.5 font-medium transition"
                  :class="sourceFilter === 'all' ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]' : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'"
                  @click="sourceFilter = 'all'"
                >
                  {{ t('filter.sourceAll') }}
                </button>
              </div>
            </div>

            <button
              v-if="hasActiveFilters"
              type="button"
              class="text-[11px] font-medium text-[var(--accent-ink)] hover:underline"
              @click="resetFilters"
            >
              {{ t('filter.reset') }}
            </button>
          </div>
          <!-- Overdue Tasks Quick Postpone Banner -->
          <div
            v-if="overdueTasks.length > 0"
            class="flex items-center justify-between gap-2 rounded-xl border border-[#C5503B]/25 bg-[#C5503B]/8 px-2.5 py-1.5 text-[11px]"
          >
            <span class="flex min-w-0 items-center gap-1.5 font-medium text-[#C5503B]">
              <Clock class="h-3.5 w-3.5 shrink-0" />
              <span class="truncate">{{ t('app.overdueBanner', { count: overdueTasks.length }) }}</span>
            </span>
            <button
              type="button"
              :disabled="postponingOverdue"
              class="shrink-0 rounded-lg bg-[#C5503B] px-2 py-0.5 text-[10px] font-medium text-white transition hover:opacity-90 disabled:opacity-50"
              @click="handlePostponeOverdueToToday"
            >
              {{ t('app.postponeToday') }}
            </button>
          </div>
        </div>

        <div class="min-h-0 flex-1 overflow-hidden">
          <QuadrantView
            v-if="leftTab === 'quadrant'"
            :todos="filteredTodos"
            :searching="Boolean(searchQuery.trim())"
            @open-create="openCreateModal"
            @toggle-complete="handleToggleComplete"
            @move-quadrant="handleMoveQuadrant"
            @edit="openEditModal"
            @delete="handleDelete"
          />
          <ListView
            v-else
            :todos="filteredTodos"
            :searching="Boolean(searchQuery.trim())"
            @open-create="openCreateModal"
            @toggle-complete="handleToggleComplete"
            @edit="openEditModal"
            @delete="handleDelete"
          />
        </div>
      </div>

      <div
        v-if="!leftCollapsed && !rightCollapsed"
        class="mx-2.5 w-1 shrink-0 cursor-col-resize rounded-full bg-[var(--border)] transition hover:bg-[var(--accent)]"
        :title="t('app.resizeTitle')"
        @mousedown.prevent="startResize"
      />

      <div v-if="!rightCollapsed" class="min-h-0 min-w-0 flex-1 overflow-hidden">
        <CalendarView
          :mode="calendarMode"
          :todos="todos"
          @update:mode="selectCalendarMode"
          @open-create="openCreateModal"
          @reschedule="handleReschedule"
          @edit="openEditModal"
        />
      </div>
    </main>
    </div>

    <TodoEditorModal
      v-if="todoModal !== null"
      :state="todoModal"
      :todos="todos"
      @close="todoModal = null"
      @create="handleCreate"
      @save="handleSaveTodo"
      @delete="handleDelete"
      @open-create-subtask="openCreateModal"
      @edit-todo="openEditModal"
      @toggle-complete="handleToggleComplete"
    />

    <SourcesModal
      v-if="sourcesOpen"
      :open="sourcesOpen"
      :initial-tab="sourcesInitialTab"
      :theme-mode="themeMode"
      :light-theme="lightTheme"
      :dark-theme="darkTheme"
      :font-family="fontFamily"
      :font-size="fontSize"
      :locale="currentLocale"
      @close="sourcesOpen = false; sourcesInitialTab = undefined"
      @synced="refreshTodos(true)"
      @update:theme-mode="selectThemeMode"
      @update:light-theme="selectLightTheme"
      @update:dark-theme="selectDarkTheme"
      @update:font-family="selectFontFamily"
      @update:font-size="selectFontSize"
      @update:locale="selectLocale"
    />

    <ReportModal
      v-if="reportOpen"
      :open="reportOpen"
      :todos="todos"
      :locale="currentLocale"
      @close="reportOpen = false"
      @open-ai-settings="reportOpen = false; openSettingsModal('push')"
    />

    <!-- In-App Reminder Banner Stack (fallback & complement to OS Toast) -->
    <TransitionGroup
      tag="div"
      name="toast-slide"
      class="pointer-events-none fixed right-4 bottom-4 z-[60] flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2"
    >
      <div
        v-for="item in activeReminders"
        :key="item.id"
        class="pointer-events-auto flex items-start gap-2.5 rounded-2xl border border-[var(--accent-border)] bg-[var(--surface)] p-3 text-xs text-[var(--ink)] shadow-lg"
      >
        <div
          class="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent)]"
        >
          <Video v-if="item.kind === 'meeting'" class="h-3.5 w-3.5" />
          <Bell v-else class="h-3.5 w-3.5" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="font-semibold text-[var(--ink-strong)]">{{ item.title }}</div>
          <div class="mt-0.5 break-words text-[11px] leading-relaxed text-[var(--ink-secondary)]">
            {{ item.body }}
          </div>
          <button
            v-if="item.link"
            type="button"
            class="mt-2 inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-[11px] font-medium text-white transition hover:bg-[var(--accent-hover)]"
            @click="handleReminderAction(item)"
          >
            <Video v-if="item.kind === 'meeting'" class="h-3 w-3" />
            <ExternalLink v-else class="h-3 w-3" />
            <span>{{ item.kind === 'meeting' ? t('reminder.joinMeeting') : t('reminder.openLink') }}</span>
          </button>
        </div>
        <button
          type="button"
          class="shrink-0 rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
          @click="dismissReminder(item.id)"
        >
          <X class="h-3.5 w-3.5" />
        </button>
      </div>
    </TransitionGroup>

    <!-- PecoFence Connection Overlay -->
    <div
      v-if="inPecoFence && pecofenceConnectionState !== 'ready'"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4 backdrop-blur-xs"
    >
      <div class="w-full max-w-sm rounded-2xl border border-[var(--border-strong)] bg-[var(--surface)] p-5 text-center shadow-2xl">
        <div class="font-editorial text-sm font-semibold text-[var(--ink-strong)]">
          {{
            pecofenceConnectionState === 'missing_token'
              ? t('pecofence.needTokenTitle')
              : t('pecofence.offlineTitle')
          }}
        </div>
        <p class="mt-2 text-xs leading-relaxed text-[var(--ink-secondary)]">
          {{
            pecofenceConnectionState === 'missing_token'
              ? t('pecofence.needTokenDesc')
              : t('pecofence.offlineDesc')
          }}
        </p>
        <button
          type="button"
          class="mt-4 inline-flex items-center gap-1.5 rounded-xl bg-[var(--accent)] px-4 py-2 text-xs font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
          @click="hydrateFromBackend"
        >
          <RefreshCw class="h-3.5 w-3.5" />
          <span>{{ t('pecofence.retry') }}</span>
        </button>
      </div>
    </div>
  </div>
</template>
