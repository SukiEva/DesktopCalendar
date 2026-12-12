<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, ExternalLink, Plus, Trash2, Video } from 'lucide-vue-next';
import { openExternalUrl } from '@/api/tauri';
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
  cardClass: string;
  dotClass: string;
  badgeClass: string;
}> = [
  {
    key: 'Q1',
    title: '重要且紧急',
    subtitle: '立即做',
    cardClass: 'border-[var(--q1-border)] bg-[var(--q1-bg)]',
    dotClass: 'bg-[var(--accent)]',
    badgeClass: 'bg-[var(--accent-soft)] text-[var(--accent-ink)]',
  },
  {
    key: 'Q2',
    title: '重要不紧急',
    subtitle: '计划做',
    cardClass: 'border-[var(--q2-border)] bg-[var(--q2-bg)]',
    dotClass: 'bg-[var(--sage)]',
    badgeClass: 'bg-[var(--sage-soft)] text-[var(--sage-ink)]',
  },
  {
    key: 'Q3',
    title: '不重要但紧急',
    subtitle: '快速做',
    cardClass: 'border-[var(--q3-border)] bg-[var(--q3-bg)]',
    dotClass: 'bg-[var(--ochre)]',
    badgeClass: 'bg-[var(--ochre-soft)] text-[var(--ochre-ink)]',
  },
  {
    key: 'Q4',
    title: '不重要不紧急',
    subtitle: '以后再说',
    cardClass: 'border-[var(--q4-border)] bg-[var(--q4-bg)]',
    dotClass: 'bg-[var(--ink-muted)]',
    badgeClass: 'bg-[var(--recessed)] text-[var(--ink-secondary)]',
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
      : `${todo.schedule.start_date.slice(5)}–${todo.schedule.end_date.slice(5)}`;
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
  <div class="flex h-full flex-col gap-2.5">
    <div class="flex items-center justify-between px-1 text-[11px] text-[var(--ink-muted)]">
      <span>点击象限快速新建 · 拖拽调整象限或排期</span>
      <label class="flex cursor-pointer items-center gap-1.5 hover:text-[var(--ink)]">
        <input v-model="showCompleted" type="checkbox" class="accent-[var(--accent)]" />
        <span>显示已完成</span>
      </label>
    </div>

    <div class="grid min-h-0 flex-1 grid-cols-2 grid-rows-2 gap-2.5">
      <section
        v-for="q in QUADRANTS"
        :key="q.key"
        class="flex min-h-0 flex-col rounded-2xl border p-3 transition"
        :class="[
          q.cardClass,
          dragOverQuadrant === q.key ? 'ring-2 ring-[var(--accent)]' : '',
        ]"
        @dragover.prevent="dragOverQuadrant = q.key"
        @dragleave="dragOverQuadrant = null"
        @drop.prevent="onDrop($event, q.key)"
      >
        <header class="mb-2.5 flex items-center justify-between gap-2">
          <div class="flex min-w-0 items-center gap-2">
            <span class="h-2 w-2 shrink-0 rounded-full" :class="q.dotClass" />
            <h3 class="truncate text-xs font-semibold text-[var(--ink-strong)]">{{ q.title }}</h3>
            <span class="rounded-md px-1.5 py-0.5 text-[10px] font-medium" :class="q.badgeClass">
              {{ q.key }}
            </span>
          </div>
          <button
            type="button"
            class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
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
            class="w-full rounded-xl border border-[var(--accent)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] placeholder-[var(--ink-faint)] shadow-xs outline-none"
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
            class="group flex items-start gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface-soft)] px-2.5 py-2 text-xs shadow-[0_1px_2px_rgba(0,0,0,0.03)] transition hover:border-[var(--border-strong)] hover:bg-[var(--surface)]"
            @dragstart="onDragStart($event, todo)"
          >
            <button
              type="button"
              class="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition"
              :class="
                todo.completed_at
                  ? 'border-[var(--accent)] bg-[var(--accent)] text-white'
                  : 'border-[var(--border-strong)] hover:border-[var(--accent)]'
              "
              @click="emit('toggleComplete', todo.id, todo.completed_at === null)"
            >
              <Check v-if="todo.completed_at" class="h-2.5 w-2.5 stroke-[3]" />
            </button>

            <div class="min-w-0 flex-1 cursor-pointer" @click="emit('edit', todo)">
              <div
                class="flex items-center gap-1 break-words leading-snug"
                :class="todo.completed_at ? 'text-[var(--ink-muted)] line-through' : 'text-[var(--ink)]'"
              >
                <Video v-if="todo.kind === 'meeting'" class="h-3 w-3 shrink-0 text-[var(--accent)]" />
                <span>{{ todo.title }}</span>
              </div>
              <div v-if="scheduleLabel(todo)" class="tabular-nums mt-0.5 text-[10px] text-[var(--ink-muted)]">
                {{ scheduleLabel(todo) }}
              </div>
            </div>

            <button
              v-if="todo.link"
              type="button"
              class="rounded-md p-0.5 text-[var(--accent)] opacity-80 transition hover:bg-[var(--accent-soft)] hover:opacity-100"
              :title="`打开链接：${todo.link}`"
              @click.stop="openExternalUrl(todo.link)"
            >
              <ExternalLink class="h-3.5 w-3.5" />
            </button>

            <button
              type="button"
              class="opacity-0 rounded-md p-0.5 text-[var(--ink-faint)] transition hover:text-[#C5503B] group-hover:opacity-100"
              title="删除"
              @click="emit('delete', todo.id)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </li>

          <li
            v-if="grouped[q.key].length === 0 && activeInputQuadrant !== q.key"
            class="flex h-full min-h-14 cursor-pointer items-center justify-center rounded-xl border border-dashed border-[var(--border-strong)] text-[11px] text-[var(--ink-muted)] transition hover:text-[var(--ink)]"
            @click="openQuickInput(q.key)"
          >
            点击添加「{{ q.subtitle }}」
          </li>
        </ul>
      </section>
    </div>
  </div>
</template>
