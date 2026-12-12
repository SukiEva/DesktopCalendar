<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, Plus, Trash2, Video } from 'lucide-vue-next';
import {
  deriveQuadrant,
  formatTimeHm,
  quadrantFlags,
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
  moveQuadrant: [id: string, quadrant: Quadrant];
  edit: [todo: Todo];
  delete: [id: string];
}>();

const showCompleted = ref(false);
const activeInputQuadrant = ref<Quadrant | null>(null);
const draftTitle = ref('');
const dragOverQuadrant = ref<Quadrant | null>(null);

const QUADRANTS: Array<{
  key: Quadrant;
  title: string;
  subtitle: string;
  accent: string;
  badge: string;
}> = [
  {
    key: 'Q1',
    title: '重要且紧急',
    subtitle: '立即做',
    accent: 'border-rose-500/35 bg-rose-500/[0.06]',
    badge: 'text-rose-300 bg-rose-500/20',
  },
  {
    key: 'Q2',
    title: '重要不紧急',
    subtitle: '计划做',
    accent: 'border-sky-500/35 bg-sky-500/[0.06]',
    badge: 'text-sky-300 bg-sky-500/20',
  },
  {
    key: 'Q3',
    title: '不重要但紧急',
    subtitle: '快速做',
    accent: 'border-amber-500/35 bg-amber-500/[0.06]',
    badge: 'text-amber-300 bg-amber-500/20',
  },
  {
    key: 'Q4',
    title: '不重要不紧急',
    subtitle: '以后再说',
    accent: 'border-slate-500/30 bg-slate-500/[0.05]',
    badge: 'text-slate-300 bg-slate-500/20',
  },
];

function scheduleSortKey(todo: Todo): number {
  if (todo.schedule.kind === 'timed') return todo.schedule.start_at;
  if (todo.schedule.kind === 'all_day') {
    return Math.floor(new Date(`${todo.schedule.start_date}T00:00:00`).getTime() / 1000);
  }
  return Number.MAX_SAFE_INTEGER;
}

const grouped = computed(() => {
  const buckets: Record<Quadrant, Todo[]> = { Q1: [], Q2: [], Q3: [], Q4: [] };
  for (const todo of props.todos) {
    if (!showCompleted.value && todo.completed_at !== null) continue;
    buckets[deriveQuadrant(todo)].push(todo);
  }
  for (const q of ['Q1', 'Q2', 'Q3', 'Q4'] as Quadrant[]) {
    buckets[q].sort((a, b) => {
      const ka = scheduleSortKey(a);
      const kb = scheduleSortKey(b);
      if (ka !== kb) return ka - kb;
      return b.created_at - a.created_at;
    });
  }
  return buckets;
});

function scheduleLabel(todo: Todo): string | null {
  if (todo.schedule.kind === 'none') return null;
  if (todo.schedule.kind === 'all_day') {
    return todo.schedule.start_date === todo.schedule.end_date
      ? todo.schedule.start_date.slice(5)
      : `${todo.schedule.start_date.slice(5)}~${todo.schedule.end_date.slice(5)}`;
  }
  const d = new Date(todo.schedule.start_at * 1000);
  const md = `${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  return `${md} ${formatTimeHm(todo.schedule.start_at)}`;
}

function openQuickInput(q: Quadrant) {
  activeInputQuadrant.value = q;
  draftTitle.value = '';
}

function submitQuickCreate(q: Quadrant) {
  const title = draftTitle.value.trim();
  if (!title) {
    activeInputQuadrant.value = null;
    return;
  }
  const flags = quadrantFlags(q);
  emit('create', {
    title,
    kind: 'task',
    important: flags.important,
    urgent: flags.urgent,
    schedule: { kind: 'none' },
  });
  draftTitle.value = '';
  activeInputQuadrant.value = null;
}

function onDragStart(e: DragEvent, todo: Todo) {
  e.dataTransfer?.setData('text/todo-id', todo.id);
  e.dataTransfer!.effectAllowed = 'move';
}

function onDrop(e: DragEvent, q: Quadrant) {
  dragOverQuadrant.value = null;
  const todoId = e.dataTransfer?.getData('text/todo-id');
  if (!todoId) return;
  emit('moveQuadrant', todoId, q);
}
</script>

<template>
  <div class="flex h-full flex-col gap-2">
    <div class="flex items-center justify-between px-1 text-xs text-slate-400">
      <span>点击象限快速新建 · 拖拽调整象限或排期</span>
      <label class="flex cursor-pointer items-center gap-1.5 hover:text-slate-200">
        <input v-model="showCompleted" type="checkbox" class="accent-sky-400" />
        <span>显示已完成</span>
      </label>
    </div>

    <div class="grid min-h-0 flex-1 grid-cols-2 grid-rows-2 gap-2">
      <section
        v-for="q in QUADRANTS"
        :key="q.key"
        class="flex min-h-0 flex-col rounded-xl border p-2.5 transition"
        :class="[
          q.accent,
          dragOverQuadrant === q.key ? 'ring-2 ring-sky-400/70' : '',
        ]"
        @dragover.prevent="dragOverQuadrant = q.key"
        @dragleave="dragOverQuadrant = null"
        @drop.prevent="onDrop($event, q.key)"
      >
        <header class="mb-2 flex items-center justify-between gap-2">
          <div class="flex items-center gap-1.5 min-w-0">
            <span class="rounded px-1.5 py-0.5 text-[10px] font-semibold" :class="q.badge">
              {{ q.key }}
            </span>
            <h3 class="truncate text-xs font-medium text-slate-200">{{ q.title }}</h3>
          </div>
          <button
            type="button"
            class="rounded p-1 text-slate-400 hover:bg-white/10 hover:text-slate-100"
            title="新建待办"
            @click="openQuickInput(q.key)"
          >
            <Plus class="h-3.5 w-3.5" />
          </button>
        </header>

        <div v-if="activeInputQuadrant === q.key" class="mb-2">
          <input
            v-model="draftTitle"
            type="text"
            autofocus
            placeholder="输入标题后回车..."
            class="w-full rounded-lg border border-sky-400/50 bg-slate-950/70 px-2.5 py-1.5 text-xs text-slate-100 placeholder-slate-500 outline-none"
            @keydown.enter.prevent="submitQuickCreate(q.key)"
            @keydown.escape="activeInputQuadrant = null"
            @blur="submitQuickCreate(q.key)"
          />
        </div>

        <ul class="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-0.5">
          <li
            v-for="todo in grouped[q.key]"
            :key="todo.id"
            draggable="true"
            class="group flex items-start gap-2 rounded-lg bg-slate-900/55 px-2 py-1.5 text-xs transition hover:bg-slate-800/75"
            @dragstart="onDragStart($event, todo)"
          >
            <button
              type="button"
              class="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border transition"
              :class="
                todo.completed_at
                  ? 'border-emerald-400 bg-emerald-500/30 text-emerald-200'
                  : 'border-slate-500 hover:border-sky-400'
              "
              @click="emit('toggleComplete', todo.id, todo.completed_at === null)"
            >
              <Check v-if="todo.completed_at" class="h-3 w-3" />
            </button>

            <div class="min-w-0 flex-1 cursor-pointer" @click="emit('edit', todo)">
              <div
                class="flex items-center gap-1 break-words leading-snug"
                :class="todo.completed_at ? 'text-slate-500 line-through' : 'text-slate-100'"
              >
                <Video v-if="todo.kind === 'meeting'" class="h-3 w-3 shrink-0 text-violet-300" />
                <span>{{ todo.title }}</span>
              </div>
              <div v-if="scheduleLabel(todo)" class="mt-0.5 text-[10px] text-slate-400">
                {{ scheduleLabel(todo) }}
              </div>
            </div>

            <button
              type="button"
              class="opacity-0 rounded p-0.5 text-slate-500 transition hover:text-rose-300 group-hover:opacity-100"
              title="删除"
              @click="emit('delete', todo.id)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </li>

          <li
            v-if="grouped[q.key].length === 0 && activeInputQuadrant !== q.key"
            class="flex h-full min-h-12 cursor-pointer items-center justify-center rounded-lg border border-dashed border-white/10 text-[11px] text-slate-500 hover:border-white/20 hover:text-slate-300"
            @click="openQuickInput(q.key)"
          >
            点击添加「{{ q.subtitle }}」
          </li>
        </ul>
      </section>
    </div>
  </div>
</template>
