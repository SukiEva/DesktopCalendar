<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, ChevronDown, ChevronRight, Plus, Trash2, Video } from 'lucide-vue-next';
import {
  deriveQuadrant,
  formatLocalDate,
  formatTimeHm,
  quadrantRank,
  type CreateTodoInput,
  type Todo,
} from '@/types/domain';

const props = defineProps<{
  todos: Todo[];
}>();

const emit = defineEmits<{
  create: [input: CreateTodoInput];
  toggleComplete: [id: string, completed: boolean];
  edit: [todo: Todo];
  delete: [id: string];
}>();

const newTitle = ref('');
const completedExpanded = ref(false);

type GroupKey = 'overdue' | 'today' | 'tomorrow' | 'next7' | 'later' | 'unscheduled';

const GROUP_META: Array<{ key: GroupKey; label: string; color: string }> = [
  { key: 'overdue', label: '已过期', color: 'text-rose-300' },
  { key: 'today', label: '今天', color: 'text-sky-300' },
  { key: 'tomorrow', label: '明天', color: 'text-emerald-300' },
  { key: 'next7', label: '未来 7 天', color: 'text-slate-200' },
  { key: 'later', label: '更晚', color: 'text-slate-300' },
  { key: 'unscheduled', label: '无排期', color: 'text-slate-400' },
];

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

function submitQuickAdd() {
  const title = newTitle.value.trim();
  if (!title) return;
  emit('create', { title, kind: 'task', schedule: { kind: 'none' } });
  newTitle.value = '';
}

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
  <div class="flex h-full flex-col gap-2.5">
    <form class="flex gap-1.5" @submit.prevent="submitQuickAdd">
      <input
        v-model="newTitle"
        type="text"
        placeholder="快速添加无排期待办，回车确认..."
        class="flex-1 rounded-lg border border-white/10 bg-slate-900/60 px-2.5 py-1.5 text-xs text-slate-100 placeholder-slate-500 outline-none focus:border-sky-400/60"
      />
      <button
        type="submit"
        class="flex items-center gap-1 rounded-lg bg-sky-500/20 px-2.5 py-1.5 text-xs text-sky-200 hover:bg-sky-500/30"
      >
        <Plus class="h-3.5 w-3.5" />
        <span>添加</span>
      </button>
    </form>

    <div class="min-h-0 flex-1 space-y-3 overflow-y-auto pr-1">
      <section v-for="group in activeGroups" :key="group.key" class="space-y-1">
        <h3 class="flex items-center justify-between px-1 text-[11px] font-medium" :class="group.color">
          <span>{{ group.label }}</span>
          <span class="text-slate-500">{{ group.items.length }}</span>
        </h3>

        <ul class="space-y-1">
          <li
            v-for="todo in group.items"
            :key="todo.id"
            draggable="true"
            class="group flex items-center gap-2 rounded-lg bg-slate-900/55 px-2.5 py-1.5 text-xs hover:bg-slate-800/75"
            @dragstart="onDragStart($event, todo)"
          >
            <button
              type="button"
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded border border-slate-500 hover:border-sky-400"
              @click="emit('toggleComplete', todo.id, true)"
            />
            <span class="rounded bg-white/10 px-1 py-0.5 text-[10px] text-slate-300">
              {{ deriveQuadrant(todo) }}
            </span>
            <Video v-if="todo.kind === 'meeting'" class="h-3.5 w-3.5 shrink-0 text-violet-300" />
            <span
              class="min-w-0 flex-1 cursor-pointer truncate text-slate-100"
              @click="emit('edit', todo)"
            >
              {{ todo.title }}
            </span>
            <span v-if="scheduleBadge(todo)" class="text-[10px] text-slate-400">
              {{ scheduleBadge(todo) }}
            </span>
            <button
              type="button"
              class="opacity-0 text-slate-500 hover:text-rose-300 group-hover:opacity-100"
              @click="emit('delete', todo.id)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </li>
        </ul>
      </section>

      <p v-if="activeGroups.length === 0" class="py-8 text-center text-xs text-slate-500">
        暂无未完成待办
      </p>

      <section v-if="completedTodos.length > 0" class="border-t border-white/10 pt-2">
        <button
          type="button"
          class="flex w-full items-center gap-1 px-1 py-1 text-[11px] text-slate-400 hover:text-slate-200"
          @click="completedExpanded = !completedExpanded"
        >
          <ChevronDown v-if="completedExpanded" class="h-3.5 w-3.5" />
          <ChevronRight v-else class="h-3.5 w-3.5" />
          <span>已完成（{{ completedTodos.length }}）</span>
        </button>

        <ul v-if="completedExpanded" class="mt-1 space-y-1">
          <li
            v-for="todo in completedTodos"
            :key="todo.id"
            class="group flex items-center gap-2 rounded-lg bg-slate-900/35 px-2.5 py-1.5 text-xs text-slate-500"
          >
            <button
              type="button"
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded border border-emerald-400/70 bg-emerald-500/20 text-emerald-200"
              @click="emit('toggleComplete', todo.id, false)"
            >
              <Check class="h-3 w-3" />
            </button>
            <span
              class="min-w-0 flex-1 cursor-pointer truncate line-through"
              @click="emit('edit', todo)"
            >
              {{ todo.title }}
            </span>
            <button
              type="button"
              class="opacity-0 text-slate-500 hover:text-rose-300 group-hover:opacity-100"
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
