<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, ChevronDown, ChevronRight, ExternalLink, Plus, Trash2, Video } from 'lucide-vue-next';
import { openExternalUrl } from '@/api/tauri';
import {
  deriveQuadrant,
  formatLocalDate,
  formatTimeHm,
  quadrantRank,
  type CreateTodoInput,
  type Quadrant,
  type Todo,
} from '@/types/domain';

const props = defineProps<{
  todos: Todo[];
}>();

const emit = defineEmits<{
  openCreate: [draft: Partial<CreateTodoInput>];
  toggleComplete: [id: string, completed: boolean];
  edit: [todo: Todo];
  delete: [id: string];
}>();

const completedExpanded = ref(false);

type GroupKey = 'overdue' | 'today' | 'tomorrow' | 'next7' | 'later' | 'unscheduled';

const GROUP_META: Array<{ key: GroupKey; label: string; color: string }> = [
  { key: 'overdue', label: '已过期', color: 'text-[#C5503B]' },
  { key: 'today', label: '今天', color: 'text-[var(--accent-ink)]' },
  { key: 'tomorrow', label: '明天', color: 'text-[var(--sage-ink)]' },
  { key: 'next7', label: '未来 7 天', color: 'text-[var(--ink-secondary)]' },
  { key: 'later', label: '更晚', color: 'text-[var(--ink-muted)]' },
  { key: 'unscheduled', label: '无排期', color: 'text-[var(--ink-muted)]' },
];

function quadrantBadgeClass(q: Quadrant): string {
  switch (q) {
    case 'Q1':
      return 'bg-[var(--accent-soft)] text-[var(--accent-ink)]';
    case 'Q2':
      return 'bg-[var(--sage-soft)] text-[var(--sage-ink)]';
    case 'Q3':
      return 'bg-[var(--ochre-soft)] text-[var(--ochre-ink)]';
    case 'Q4':
      return 'bg-[var(--recessed)] text-[var(--ink-secondary)]';
  }
}

function classifyTodo(todo: Todo, todayStr: string, tomorrowStr: string, next7Str: string): GroupKey {
  if (todo.schedule.kind === 'none') return 'unscheduled';
  const dateStr =
    todo.schedule.kind === 'all_day'
      ? todo.schedule.start_date
      : formatLocalDate(new Date(todo.schedule.start_at * 1000));
  if (dateStr < todayStr) return 'overdue';
  if (dateStr === todayStr) return 'today';
  if (dateStr === tomorrowStr) return 'tomorrow';
  if (dateStr <= next7Str) return 'next7';
  return 'later';
}

const activeGroups = computed(() => {
  const now = new Date();
  const todayStr = formatLocalDate(now);
  const tomorrow = new Date(now);
  tomorrow.setDate(now.getDate() + 1);
  const tomorrowStr = formatLocalDate(tomorrow);
  const next7 = new Date(now);
  next7.setDate(now.getDate() + 7);
  const next7Str = formatLocalDate(next7);

  const buckets: Record<GroupKey, Todo[]> = {
    overdue: [],
    today: [],
    tomorrow: [],
    next7: [],
    later: [],
    unscheduled: [],
  };

  for (const todo of props.todos) {
    if (todo.completed_at !== null) continue;
    buckets[classifyTodo(todo, todayStr, tomorrowStr, next7Str)].push(todo);
  }

  for (const key of Object.keys(buckets) as GroupKey[]) {
    buckets[key].sort((a, b) => {
      const qa = quadrantRank(deriveQuadrant(a));
      const qb = quadrantRank(deriveQuadrant(b));
      if (qa !== qb) return qa - qb;
      return b.created_at - a.created_at;
    });
  }

  return GROUP_META.map((meta) => ({ ...meta, items: buckets[meta.key] })).filter(
    (g) => g.items.length > 0,
  );
});

const completedTodos = computed(() =>
  props.todos
    .filter((t) => t.completed_at !== null)
    .sort((a, b) => (b.completed_at ?? 0) - (a.completed_at ?? 0)),
);

function onDragStart(e: DragEvent, todo: Todo) {
  e.dataTransfer?.setData('text/todo-id', todo.id);
  e.dataTransfer!.effectAllowed = 'move';
}

function scheduleBadge(todo: Todo): string | null {
  if (todo.schedule.kind === 'none') return null;
  if (todo.schedule.kind === 'all_day') return todo.schedule.start_date.slice(5);
  return formatTimeHm(todo.schedule.start_at);
}
</script>

<template>
  <div class="flex h-full flex-col gap-3">
    <div class="flex items-center justify-between px-1">
      <span class="text-[11px] text-[var(--ink-muted)]">按排期时间分组 · 组内按象限排序</span>
      <button
        type="button"
        class="flex items-center gap-1 rounded-xl bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
        @click="emit('openCreate', { kind: 'task', schedule: { kind: 'none' } })"
      >
        <Plus class="h-3.5 w-3.5" />
        <span>新建待办</span>
      </button>
    </div>

    <div class="min-h-0 flex-1 space-y-3.5 overflow-y-auto pr-1">
      <section v-for="group in activeGroups" :key="group.key" class="space-y-1.5">
        <h3 class="flex items-center justify-between px-1 text-[11px] font-semibold" :class="group.color">
          <span>{{ group.label }}</span>
          <span class="tabular-nums text-[var(--ink-muted)]">{{ group.items.length }}</span>
        </h3>

        <ul class="space-y-1.5">
          <li
            v-for="todo in group.items"
            :key="todo.id"
            draggable="true"
            class="group flex items-center gap-2.5 rounded-xl border border-[var(--border)] bg-[var(--surface-soft)] px-3 py-2 text-xs transition hover:border-[var(--border-strong)] hover:bg-[var(--surface)]"
            @dragstart="onDragStart($event, todo)"
          >
            <button
              type="button"
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border border-[var(--border-strong)] transition hover:border-[var(--accent)]"
              @click="emit('toggleComplete', todo.id, true)"
            />
            <span
              class="shrink-0 rounded-md px-1.5 py-0.5 text-[10px] font-medium"
              :class="quadrantBadgeClass(deriveQuadrant(todo))"
            >
              {{ deriveQuadrant(todo) }}
            </span>
            <Video v-if="todo.kind === 'meeting'" class="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
            <span
              class="min-w-0 flex-1 cursor-pointer truncate text-[var(--ink)]"
              :title="todo.title"
              @click="emit('edit', todo)"
            >
              {{ todo.title }}
            </span>
            <span v-if="scheduleBadge(todo)" class="tabular-nums shrink-0 text-[10px] text-[var(--ink-muted)]">
              {{ scheduleBadge(todo) }}
            </span>
            <button
              v-if="todo.link"
              type="button"
              class="shrink-0 rounded p-0.5 text-[var(--accent)] opacity-80 transition hover:bg-[var(--accent-soft)] hover:opacity-100"
              :title="`打开链接：${todo.link}`"
              @click.stop="openExternalUrl(todo.link)"
            >
              <ExternalLink class="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              class="hidden shrink-0 text-[var(--ink-faint)] transition hover:text-[#C5503B] group-hover:flex"
              @click="emit('delete', todo.id)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </li>
        </ul>
      </section>

      <p v-if="activeGroups.length === 0" class="py-10 text-center text-xs text-[var(--ink-muted)]">
        暂无未完成待办
      </p>

      <section v-if="completedTodos.length > 0" class="border-t border-[var(--border)] pt-2.5">
        <button
          type="button"
          class="flex w-full items-center gap-1 px-1 py-1 text-[11px] font-medium text-[var(--ink-muted)] hover:text-[var(--ink)]"
          @click="completedExpanded = !completedExpanded"
        >
          <ChevronDown v-if="completedExpanded" class="h-3.5 w-3.5" />
          <ChevronRight v-else class="h-3.5 w-3.5" />
          <span>已完成（{{ completedTodos.length }}）</span>
        </button>

        <ul v-if="completedExpanded" class="mt-1.5 space-y-1">
          <li
            v-for="todo in completedTodos"
            :key="todo.id"
            class="group flex items-center gap-2.5 rounded-xl border border-[var(--border)] bg-[var(--surface-muted)] px-3 py-1.5 text-xs text-[var(--ink-muted)]"
          >
            <button
              type="button"
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border border-[var(--accent)] bg-[var(--accent)] text-white"
              @click="emit('toggleComplete', todo.id, false)"
            >
              <Check class="h-2.5 w-2.5 stroke-[3]" />
            </button>
            <span
              class="min-w-0 flex-1 cursor-pointer truncate line-through"
              @click="emit('edit', todo)"
            >
              {{ todo.title }}
            </span>
            <button
              type="button"
              class="opacity-0 text-[var(--ink-faint)] hover:text-[#C5503B] group-hover:opacity-100"
              @click="emit('delete', todo.id)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </li>
        </ul>
      </section>
    </div>
  </div>
</template>
