<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import {
  Calendar,
  LayoutGrid,
  ListTodo,
  Lock,
  Monitor,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  Pin,
  PinOff,
  RefreshCw,
  Settings,
  Sun,
  Unlock,
} from 'lucide-vue-next';
import QuadrantView from '@/components/QuadrantView.vue';
import ListView from '@/components/ListView.vue';
import CalendarView from '@/components/CalendarView.vue';
import TodoEditorModal, { type TodoModalState } from '@/components/TodoEditorModal.vue';
import SourcesModal from '@/components/SourcesModal.vue';
import {
  createTodo,
  deleteTodo,
  getSettings,
  listTodos,
  onOpenSettings,
  onTodosChanged,
  onWindowModeChanged,
  saveWindowLayout,
  setWindowLocked,
  setWindowMode,
  setWindowOpacity,
  toggleTodoComplete,
  updateTodo,
} from '@/api/tauri';
import {
  applyThemePreset,
  resolveAppearance,
  resolveThemePreset,
} from '@/themes/presets';
import {
  quadrantFlags,
  type CreateTodoInput,
  type Quadrant,
  type Schedule,
  type ThemeMode,
  type Todo,
  type UpdateTodoInput,
  type WindowMode,
} from '@/types/domain';

const todos = ref<Todo[]>([]);
const refreshing = ref(false);
const todoModal = ref<TodoModalState>(null);
const sourcesOpen = ref(false);
const leftTab = ref<'quadrant' | 'list'>('quadrant');
const calendarMode = ref<'month' | 'week'>('month');
const windowMode = ref<WindowMode>('desktop');
const themeMode = ref<ThemeMode>('light');
const lightTheme = ref('claude-light');
const darkTheme = ref('claude-dark');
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

async function refreshTodos() {
  todos.value = await listTodos(true);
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

onMounted(async () => {
  const settings = await getSettings();
  windowMode.value = settings.window.mode;
  themeMode.value = settings.window.theme_mode ?? 'light';
  lightTheme.value = settings.window.light_theme ?? 'claude-light';
  darkTheme.value = settings.window.dark_theme ?? 'claude-dark';
  applyCurrentTheme();

  mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
  mediaQuery.addEventListener('change', handleSystemThemeChange);

  locked.value = settings.window.locked;
  opacity.value = settings.window.opacity;
  splitRatio.value = settings.window.split_ratio;
  leftCollapsed.value = settings.window.left_collapsed;
  rightCollapsed.value = settings.window.right_collapsed;
  leftTab.value = settings.window.left_tab;
  calendarMode.value = settings.window.calendar_view;

  await refreshTodos();
  unlistenTodos = await onTodosChanged(refreshTodos);
  unlistenWindowMode = await onWindowModeChanged((mode) => {
    windowMode.value = mode;
  });
  unlistenOpenSettings = await onOpenSettings(() => {
    sourcesOpen.value = true;
  });
});

onUnmounted(() => {
  unlistenTodos?.();
  unlistenWindowMode?.();
  unlistenOpenSettings?.();
  mediaQuery?.removeEventListener('change', handleSystemThemeChange);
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

function toggleLightDark() {
  const current = resolveAppearance(themeMode.value);
  selectThemeMode(current === 'light' ? 'dark' : 'light');
}

function themeButtonTitle(): string {
  const active = resolveThemePreset(themeMode.value, lightTheme.value, darkTheme.value);
  const modeText =
    themeMode.value === 'system'
      ? '跟随系统'
      : themeMode.value === 'light'
        ? '浅色'
        : '深色';
  const nextText = active.group === 'light' ? '深色' : '浅色';
  return `${modeText} · ${active.name}，点击切换${nextText}`;
}

async function handleCreate(input: CreateTodoInput) {
  await createTodo(input);
  todoModal.value = null;
  await refreshTodos();
}

function openCreateModal(draft: Partial<CreateTodoInput>) {
  todoModal.value = { mode: 'create', draft };
}

function openEditModal(todo: Todo) {
  todoModal.value = { mode: 'edit', todo };
}

async function handleToggleComplete(id: string, completed: boolean) {
  await toggleTodoComplete(id, completed);
  await refreshTodos();
}

async function handleMoveQuadrant(id: string, q: Quadrant) {
  const flags = quadrantFlags(q);
  await updateTodo({ id, important: flags.important, urgent: flags.urgent });
  await refreshTodos();
}

async function handleReschedule(id: string, schedule: Schedule) {
  await updateTodo({ id, schedule });
  await refreshTodos();
}

async function handleDelete(id: string) {
  await deleteTodo(id);
  if (todoModal.value?.mode === 'edit' && todoModal.value.todo.id === id) {
    todoModal.value = null;
  }
  await refreshTodos();
}

async function handleSaveTodo(input: UpdateTodoInput) {
  await updateTodo(input);
  todoModal.value = null;
  await refreshTodos();
}

async function handleToggleWindowMode() {
  const next: WindowMode = windowMode.value === 'desktop' ? 'floating' : 'desktop';
  windowMode.value = await setWindowMode(next);
}

async function handleToggleLocked() {
  locked.value = !locked.value;
  await setWindowLocked(locked.value);
}

async function handleOpacityChange(e: Event) {
  const val = Number((e.target as HTMLInputElement).value);
  opacity.value = val;
  await setWindowOpacity(val);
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

function selectCalendarMode(mode: 'month' | 'week') {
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
  <div
    class="flex h-full w-full flex-col overflow-hidden rounded-2xl border border-[var(--border-strong)] text-[var(--ink)] backdrop-blur-xl transition-colors"
    :style="{
      backgroundColor: `rgba(var(--bg-rgb), ${opacity})`,
      boxShadow: 'var(--shadow-window)',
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
            DesktopCalendar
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
            <span>四象限</span>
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
            <span>列表</span>
          </button>
        </div>
      </div>

      <div class="flex items-center gap-2 text-xs text-[var(--ink-muted)]">
        <label class="flex items-center gap-1.5 text-[11px]" title="背景透明度">
          <span>透明</span>
          <input
            type="range"
            min="0.45"
            max="1"
            step="0.02"
            :value="opacity"
            class="h-1 w-14 cursor-pointer accent-[var(--accent)]"
            @input="handleOpacityChange"
          />
        </label>

        <button
          type="button"
          class="rounded-lg p-1.5 text-[var(--ink-secondary)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
          title="刷新待办数据"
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
          class="flex items-center gap-1 rounded-lg border border-transparent px-2.5 py-1 text-xs font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border)] hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
          title="打开设置（外部来源、主题与提醒）"
          @click="sourcesOpen = true"
        >
          <Settings class="h-3.5 w-3.5 text-[var(--accent)]" />
          <span>设置</span>
        </button>

        <button
          type="button"
          class="flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium transition"
          :class="
            windowMode === 'floating'
              ? 'border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent-ink)]'
              : 'border-[var(--border)] bg-[var(--surface-soft)] text-[var(--ink-secondary)] hover:bg-[var(--surface)] hover:text-[var(--ink-strong)]'
          "
          :title="windowMode === 'desktop' ? '当前已嵌入桌面，点击浮起置顶' : '当前浮起置顶，点击钉回桌面'"
          @click="handleToggleWindowMode"
        >
          <Pin v-if="windowMode === 'desktop'" class="h-3.5 w-3.5" />
          <PinOff v-else class="h-3.5 w-3.5" />
          <span>{{ windowMode === 'desktop' ? '嵌入桌面' : '浮起置顶' }}</span>
        </button>

        <button
          type="button"
          class="rounded-lg p-1.5 transition"
          :class="
            locked
              ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
              : 'text-[var(--ink-muted)] hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]'
          "
          :title="locked ? '已锁定位置，点击解锁' : '锁定窗口位置'"
          @click="handleToggleLocked"
        >
          <Lock v-if="locked" class="h-3.5 w-3.5" />
          <Unlock v-else class="h-3.5 w-3.5" />
        </button>

        <div class="flex items-center gap-0.5 border-l border-[var(--border)] pl-1.5">
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
            :title="leftCollapsed ? '展开左栏' : '折叠左栏'"
            @click="toggleLeftCollapse"
          >
            <PanelLeftOpen v-if="leftCollapsed" class="h-3.5 w-3.5" />
            <PanelLeftClose v-else class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--surface-soft)] hover:text-[var(--ink-strong)]"
            :title="rightCollapsed ? '展开日历栏' : '折叠日历栏'"
            @click="toggleRightCollapse"
          >
            <PanelRightOpen v-if="rightCollapsed" class="h-3.5 w-3.5" />
            <PanelRightClose v-else class="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </header>

    <!-- Main Split Pane -->
    <main class="flex min-h-0 flex-1 overflow-hidden p-3.5">
      <div
        v-if="!leftCollapsed"
        class="min-h-0 min-w-0 overflow-hidden"
        :style="{ width: rightCollapsed ? '100%' : `${splitRatio * 100}%` }"
      >
        <QuadrantView
          v-if="leftTab === 'quadrant'"
          :todos="todos"
          @open-create="openCreateModal"
          @toggle-complete="handleToggleComplete"
          @move-quadrant="handleMoveQuadrant"
          @edit="openEditModal"
          @delete="handleDelete"
        />
        <ListView
          v-else
          :todos="todos"
          @open-create="openCreateModal"
          @toggle-complete="handleToggleComplete"
          @edit="openEditModal"
          @delete="handleDelete"
        />
      </div>

      <div
        v-if="!leftCollapsed && !rightCollapsed"
        class="mx-2.5 w-1 shrink-0 cursor-col-resize rounded-full bg-[var(--border)] transition hover:bg-[var(--accent)]"
        title="拖动调节分栏比例"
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

    <TodoEditorModal
      :state="todoModal"
      @close="todoModal = null"
      @create="handleCreate"
      @save="handleSaveTodo"
      @delete="handleDelete"
    />

    <SourcesModal
      :open="sourcesOpen"
      :theme-mode="themeMode"
      :light-theme="lightTheme"
      :dark-theme="darkTheme"
      @close="sourcesOpen = false"
      @synced="refreshTodos"
      @update:theme-mode="selectThemeMode"
      @update:light-theme="selectLightTheme"
      @update:dark-theme="selectDarkTheme"
    />
  </div>
</template>
