<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, ChevronDown, ChevronRight, Plus, Trash2, Video } from 'lucide-vue-next';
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
  create: [input: CreateTodoInput];
  toggleComplete: [id: string, completed: boolean];
  edit: [todo: Todo];
  delete: [id: string];
}>();

const newTitle = ref('');
const completedExpanded = ref(false);

type GroupKey = 'overdue' | 'today' | 'tomorrow' | 'next7' | 'later' | 'unscheduled';

const GROUP_META: Array<{ key: GroupKey; label: string; color: string }> = [
  { key: 'overdue', label: '已过期', color: 'text-[#C5503B]' },
  { key: 'today', label: '今天', color: 'text-[#B85838]' },
  { key: 'tomorrow', label: '明天', color: 'text-[#3F6B55]' },
  { key: 'next7', label: '未来 7 天', color: 'text-[#4F4B45]' },
  { key: 'later', label: '更晚', color: 'text-[#6F6B63]' },
  { key: 'unscheduled', label: '无排期', color: 'text-[#8C877E]' },
];

function quadrantBadgeClass(q: Quadrant): string {
  switch (q) {
    case 'Q1':
      return 'bg-[#D97757]/12 text-[#B85838]';
    case 'Q2':
      return 'bg-[#5B8A72]/12 text-[#3F6B55]';
    case 'Q3':
      return 'bg-[#C48A3A]/14 text-[#996822]';
    case 'Q4':
      return 'bg-[#948E84]/15 text-[#666159]';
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
  <div class="flex h-full flex-col gap-3">
    <form class="flex gap-2" @submit.prevent="submitQuickAdd">
      <input
        v-model="newTitle"
        type="text"
        placeholder="快速添加无排期待办，回车确认..."
        class="flex-1 rounded-xl border border-[#E2DDD2] bg-white/95 px-3 py-2 text-xs text-[#24221F] placeholder-[#A29C92] shadow-[0_1px_2px_rgba(36,34,31,0.03)] outline-none focus:border-[#D97757]"
      />
      <button
        type="submit"
        class="flex items-center gap-1 rounded-xl bg-[#D97757] px-3 py-2 text-xs font-medium text-white shadow-xs transition hover:bg-[#C56444]"
      >
        <Plus class="h-3.5 w-3.5" />
        <span>添加</span>
      </button>
    </form>

    <div class="min-h-0 flex-1 space-y-3.5 overflow-y-auto pr-1">
      <section v-for="group in activeGroups" :key="group.key" class="space-y-1.5">
        <h3 class="flex items-center justify-between px-1 text-[11px] font-semibold" :class="group.color">
          <span>{{ group.label }}</span>
          <span class="tabular-nums text-[#9A948A]">{{ group.items.length }}</span>
        </h3>

        <ul class="space-y-1.5">
          <li
            v-for="todo in group.items"
            :key="todo.id"
            draggable="true"
            class="group flex items-center gap-2.5 rounded-xl border border-[#ECE8DF] bg-white/95 px-3 py-2 text-xs shadow-[0_1px_2px_rgba(36,34,31,0.03)] transition hover:border-[#DED8CB]"
            @dragstart="onDragStart($event, todo)"
          >
            <button
              type="button"
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border border-[#C9C3B8] transition hover:border-[#D97757]"
              @click="emit('toggleComplete', todo.id, true)"
            />
            <span
              class="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
              :class="quadrantBadgeClass(deriveQuadrant(todo))"
            >
              {{ deriveQuadrant(todo) }}
            </span>
            <Video v-if="todo.kind === 'meeting'" class="h-3.5 w-3.5 shrink-0 text-[#D97757]" />
            <span
              class="min-w-0 flex-1 cursor-pointer truncate text-[#24221F]"
              @click="emit('edit', todo)"
            >
              {{ todo.title }}
            </span>
            <span v-if="scheduleBadge(todo)" class="tabular-nums text-[10px] text-[#8C877E]">
              {{ scheduleBadge(todo) }}
            </span>
            <button
              type="button"
              class="opacity-0 text-[#A29C92] transition hover:text-[#C5503B] group-hover:opacity-100"
              @click="emit('delete', todo.id)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </li>
        </ul>
      </section>

      <p v-if="activeGroups.length === 0" class="py-10 text-center text-xs text-[#9A948A]">
        暂无未完成待办
      </p>

      <section v-if="completedTodos.length > 0" class="border-t border-[#E7E3D9] pt-2.5">
        <button
          type="button"
          class="flex w-full items-center gap-1 px-1 py-1 text-[11px] font-medium text-[#7D786F] hover:text-[#24221F]"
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
            class="group flex items-center gap-2.5 rounded-xl border border-[#EFECE5] bg-white/60 px-3 py-1.5 text-xs text-[#9A948A]"
          >
            <button
              type="button"
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border border-[#D97757] bg-[#D97757] text-white"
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
              class="opacity-0 text-[#A29C92] hover:text-[#C5503B] group-hover:opacity-100"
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
