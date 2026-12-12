<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, ExternalLink, GripVertical, Maximize2, Minimize2, Plus, Trash2, Video } from 'lucide-vue-next';
import { openExternalUrl } from '@/api/tauri';
import { t } from '@/i18n';
import {
  deriveQuadrant,
  formatLocalDate,
  formatTimeHm,
  quadrantFlags,
  type CreateTodoInput,
  type Quadrant,
  type Todo,
} from '@/types/domain';

const props = defineProps<{
  todos: Todo[];
  searching?: boolean;
}>();

const emit = defineEmits<{
  openCreate: [draft: Partial<CreateTodoInput>];
  toggleComplete: [id: string, completed: boolean];
  moveQuadrant: [id: string, quadrant: Quadrant];
  reorderInQuadrant: [draggedId: string, quadrant: Quadrant, orderedIds: string[]];
  edit: [todo: Todo];
  delete: [id: string];
}>();

const showCompleted = ref(false);
const scope = ref<'recent' | 'all'>('recent');
const focusedQuadrant = ref<Quadrant | null>(null);
const dragOverQuadrant = ref<Quadrant | null>(null);
const dragOverCard = ref<{ id: string; pos: 'before' | 'after' } | null>(null);

const QUADRANTS = computed<
  Array<{
    key: Quadrant;
    title: string;
    subtitle: string;
    cardClass: string;
    dotClass: string;
    badgeClass: string;
  }>
>(() => [
  {
    key: 'Q1',
    title: t('quadrant.q1.title'),
    subtitle: t('quadrant.q1.sub'),
    cardClass: 'border-[var(--q1-border)] bg-[var(--q1-bg)]',
    dotClass: 'bg-[var(--accent)]',
    badgeClass: 'bg-[var(--accent-soft)] text-[var(--accent-ink)]',
  },
  {
    key: 'Q2',
    title: t('quadrant.q2.title'),
    subtitle: t('quadrant.q2.sub'),
    cardClass: 'border-[var(--q2-border)] bg-[var(--q2-bg)]',
    dotClass: 'bg-[var(--sage)]',
    badgeClass: 'bg-[var(--sage-soft)] text-[var(--sage-ink)]',
  },
  {
    key: 'Q3',
    title: t('quadrant.q3.title'),
    subtitle: t('quadrant.q3.sub'),
    cardClass: 'border-[var(--q3-border)] bg-[var(--q3-bg)]',
    dotClass: 'bg-[var(--ochre)]',
    badgeClass: 'bg-[var(--ochre-soft)] text-[var(--ochre-ink)]',
  },
  {
    key: 'Q4',
    title: t('quadrant.q4.title'),
    subtitle: t('quadrant.q4.sub'),
    cardClass: 'border-[var(--q4-border)] bg-[var(--q4-bg)]',
    dotClass: 'bg-[var(--ink-muted)]',
    badgeClass: 'bg-[var(--recessed)] text-[var(--ink-secondary)]',
  },
]);

function scheduleSortKey(todo: Todo): number {
  if (todo.schedule.kind === 'timed') return todo.schedule.start_at;
  if (todo.schedule.kind === 'all_day') {
    return Math.floor(new Date(`${todo.schedule.start_date}T00:00:00`).getTime() / 1000);
  }
  return Number.MAX_SAFE_INTEGER;
}

function isInRecentScope(todo: Todo, next7Str: string): boolean {
  if (todo.schedule.kind === 'none') return true;
  const dateStr =
    todo.schedule.kind === 'all_day'
      ? todo.schedule.start_date
      : formatLocalDate(new Date(todo.schedule.start_at * 1000));
  return dateStr <= next7Str;
}

const visibleQuadrants = computed(() =>
  focusedQuadrant.value
    ? QUADRANTS.value.filter((q) => q.key === focusedQuadrant.value)
    : QUADRANTS.value,
);

const grouped = computed(() => {
  const next7 = new Date();
  next7.setDate(next7.getDate() + 7);
  const next7Str = formatLocalDate(next7);
  const useRecent = scope.value === 'recent' && !props.searching;

  const buckets: Record<Quadrant, Todo[]> = { Q1: [], Q2: [], Q3: [], Q4: [] };
  for (const todo of props.todos) {
    if (!showCompleted.value && todo.completed_at !== null) continue;
    if (useRecent && !isInRecentScope(todo, next7Str)) continue;
    buckets[deriveQuadrant(todo)].push(todo);
  }
  for (const q of ['Q1', 'Q2', 'Q3', 'Q4'] as Quadrant[]) {
    buckets[q].sort((a, b) => {
      const aOrdered = a.sort_order > 0;
      const bOrdered = b.sort_order > 0;
      if (aOrdered && bOrdered && a.sort_order !== b.sort_order) {
        return a.sort_order - b.sort_order;
      }
      if (aOrdered !== bOrdered) return aOrdered ? -1 : 1;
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

function openQuickCreate(q: Quadrant) {
  const flags = quadrantFlags(q);
  emit('openCreate', {
    kind: 'task',
    important: flags.important,
    urgent: flags.urgent,
    schedule: { kind: 'none' },
  });
}

function onDragStart(e: DragEvent, todo: Todo) {
  e.dataTransfer?.setData('text/todo-id', todo.id);
  e.dataTransfer!.effectAllowed = 'move';
}

function onDragEnd() {
  dragOverQuadrant.value = null;
  dragOverCard.value = null;
}

function onCardDragOver(e: DragEvent, todo: Todo, q: Quadrant) {
  dragOverQuadrant.value = q;
  const el = e.currentTarget as HTMLElement;
  const rect = el.getBoundingClientRect();
  const pos = e.clientY < rect.top + rect.height / 2 ? 'before' : 'after';
  dragOverCard.value = { id: todo.id, pos };
}

function onCardDrop(e: DragEvent, targetTodo: Todo, q: Quadrant) {
  const pos = dragOverCard.value?.id === targetTodo.id ? dragOverCard.value.pos : 'after';
  dragOverQuadrant.value = null;
  dragOverCard.value = null;

  const draggedId = e.dataTransfer?.getData('text/todo-id');
  if (!draggedId || draggedId === targetTodo.id) return;

  const ids = grouped.value[q].map((item) => item.id).filter((id) => id !== draggedId);
  const targetIdx = ids.indexOf(targetTodo.id);
  if (targetIdx === -1) return;
  const insertAt = pos === 'before' ? targetIdx : targetIdx + 1;
  ids.splice(insertAt, 0, draggedId);
  emit('reorderInQuadrant', draggedId, q, ids);
}

function onDropQuadrant(e: DragEvent, q: Quadrant) {
  dragOverQuadrant.value = null;
  dragOverCard.value = null;
  const todoId = e.dataTransfer?.getData('text/todo-id');
  if (!todoId) return;
  emit('moveQuadrant', todoId, q);
}
</script>

<template>
  <div class="flex h-full flex-col gap-2">
    <div class="flex items-center justify-between gap-2 px-0.5 text-[11px] text-[var(--ink-muted)]">
      <div class="flex items-center gap-1.5">
        <div class="flex rounded-lg bg-[var(--recessed)] p-0.5">
          <button
            type="button"
            class="rounded-md px-2 py-0.5 font-medium transition"
            :class="
              scope === 'recent' && !searching
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            :title="t('quadrant.scopeRecentTitle')"
            @click="scope = 'recent'"
          >
            {{ t('quadrant.scopeRecent') }}
          </button>
          <button
            type="button"
            class="rounded-md px-2 py-0.5 font-medium transition"
            :class="
              scope === 'all' || searching
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-xs'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            :title="t('quadrant.scopeAllTitle')"
            @click="scope = 'all'"
          >
            {{ t('quadrant.scopeAll') }}
          </button>
        </div>
        <span class="hidden truncate xl:inline">{{ t('quadrant.hint') }}</span>
      </div>

      <label class="flex shrink-0 cursor-pointer items-center gap-1.5 hover:text-[var(--ink)]">
        <input v-model="showCompleted" type="checkbox" class="accent-[var(--accent)]" />
        <span>{{ t('quadrant.showCompleted') }}</span>
      </label>
    </div>

    <div
      class="grid min-h-0 flex-1 gap-2.5"
      :class="focusedQuadrant ? 'grid-cols-1 grid-rows-1' : 'grid-cols-2 grid-rows-2'"
    >
      <section
        v-for="q in visibleQuadrants"
        :key="q.key"
        class="flex min-h-0 min-w-0 flex-col overflow-hidden rounded-2xl border p-3 transition"
        :class="[
          q.cardClass,
          dragOverQuadrant === q.key ? 'ring-2 ring-[var(--accent)]' : '',
        ]"
        @dragover.prevent="dragOverQuadrant = q.key"
        @dragleave="dragOverQuadrant = null"
        @drop.prevent="onDropQuadrant($event, q.key)"
      >
        <header class="mb-2.5 flex items-center justify-between gap-1.5">
          <div class="flex min-w-0 items-center gap-1.5">
            <span class="h-2 w-2 shrink-0 rounded-full" :class="q.dotClass" />
            <h3 class="truncate text-xs font-semibold text-[var(--ink-strong)]">{{ q.title }}</h3>
            <span class="tabular-nums shrink-0 rounded-md px-1.5 py-0.5 text-[10px] font-medium" :class="q.badgeClass">
              {{ grouped[q.key].length }}
            </span>
          </div>
          <div class="flex shrink-0 items-center gap-0.5">
            <button
              type="button"
              class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
              :title="focusedQuadrant === q.key ? t('quadrant.focusExit') : t('quadrant.focusEnter')"
              @click="focusedQuadrant = focusedQuadrant === q.key ? null : q.key"
            >
              <Minimize2 v-if="focusedQuadrant === q.key" class="h-3 w-3" />
              <Maximize2 v-else class="h-3 w-3" />
            </button>
            <button
              type="button"
              class="rounded-lg p-1 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
              :title="t('quadrant.newTodo')"
              @click="openQuickCreate(q.key)"
            >
              <Plus class="h-3.5 w-3.5" />
            </button>
          </div>
        </header>

        <ul class="min-h-0 flex-1 space-y-1.5 overflow-x-hidden overflow-y-auto pr-0.5">
          <li
            v-for="todo in grouped[q.key]"
            :key="todo.id"
            draggable="true"
            class="group relative flex min-w-0 items-start gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--surface-soft)] px-2 py-2 text-xs shadow-[0_1px_2px_rgba(0,0,0,0.03)] transition hover:border-[var(--border-strong)] hover:bg-[var(--surface)]"
            :class="[
              dragOverCard?.id === todo.id && dragOverCard.pos === 'before'
                ? 'border-t-2 border-t-[var(--accent)]'
                : '',
              dragOverCard?.id === todo.id && dragOverCard.pos === 'after'
                ? 'border-b-2 border-b-[var(--accent)]'
                : '',
            ]"
            @dragstart="onDragStart($event, todo)"
            @dragend="onDragEnd"
            @dragover.prevent.stop="onCardDragOver($event, todo, q.key)"
            @drop.prevent.stop="onCardDrop($event, todo, q.key)"
          >
            <GripVertical class="mt-0.5 h-3.5 w-3 shrink-0 cursor-grab text-[var(--ink-faint)] opacity-0 transition group-hover:opacity-70" />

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

            <div class="min-w-0 flex-1 cursor-pointer" :title="todo.title" @click="emit('edit', todo)">
              <div
                class="flex min-w-0 items-start gap-1 leading-snug"
                :class="todo.completed_at ? 'text-[var(--ink-muted)] line-through' : 'text-[var(--ink)]'"
              >
                <Video v-if="todo.kind === 'meeting'" class="mt-0.5 h-3 w-3 shrink-0 text-[var(--accent)]" />
                <span class="min-w-0 flex-1 line-clamp-2 break-words [overflow-wrap:anywhere]">{{ todo.title }}</span>
              </div>
              <div v-if="scheduleLabel(todo)" class="tabular-nums mt-0.5 truncate text-[10px] text-[var(--ink-muted)]">
                {{ scheduleLabel(todo) }}
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-0.5">
              <button
                v-if="todo.link"
                type="button"
                class="rounded-md p-0.5 text-[var(--accent)] opacity-80 transition hover:bg-[var(--accent-soft)] hover:opacity-100"
                :title="t('quadrant.openLink', { url: todo.link })"
                @click.stop="openExternalUrl(todo.link)"
              >
                <ExternalLink class="h-3.5 w-3.5" />
              </button>

              <button
                type="button"
                class="hidden rounded-md p-0.5 text-[var(--ink-faint)] transition hover:text-[#C5503B] group-hover:flex"
                :title="t('quadrant.delete')"
                @click="emit('delete', todo.id)"
              >
                <Trash2 class="h-3.5 w-3.5" />
              </button>
            </div>
          </li>

          <li
            v-if="grouped[q.key].length === 0"
            class="flex h-full min-h-14 cursor-pointer items-center justify-center rounded-xl border border-dashed border-[var(--border-strong)] text-[11px] text-[var(--ink-muted)] transition hover:text-[var(--ink)]"
            @click="openQuickCreate(q.key)"
          >
            {{ t('quadrant.emptyHint', { sub: q.subtitle }) }}
          </li>
        </ul>
      </section>
    </div>
  </div>
</template>
