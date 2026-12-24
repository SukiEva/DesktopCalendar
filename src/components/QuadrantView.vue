<script setup lang="ts">
import { computed, ref } from 'vue';
import {
  Check,
  ChevronDown,
  ChevronRight,
  ExternalLink,
  Maximize2,
  Minimize2,
  Plus,
  Repeat,
  Trash2,
  Video,
} from 'lucide-vue-next';
import ToggleSwitch from '@/components/ToggleSwitch.vue';
import SubtaskTree from '@/components/SubtaskTree.vue';
import { openExternalUrl } from '@/api/tauri';
import { t } from '@/i18n';
import { formatRecurrenceLabel } from '@/utils/recurrence';
import {
  beginTodoDrag,
  clearTodoDrag,
  isLeavingContainer,
  readDraggedTodoId,
} from '@/utils/dragState';
import {
  buildChildrenMap,
  buildSubtreeStatsMap,
  hasMatchingDescendant,
  scheduleSortKey,
  type SubtreeStats,
} from '@/utils/todoTree';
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
  edit: [todo: Todo];
  delete: [id: string];
}>();

const showCompleted = ref(false);
const scope = ref<'recent' | 'all'>('recent');
const focusedQuadrant = ref<Quadrant | null>(null);
const dragOverQuadrant = ref<Quadrant | null>(null);
const expandedIds = ref<Set<string>>(new Set());

const todosById = computed(() => new Map(props.todos.map((item) => [item.id, item])));
const childrenMap = computed(() => buildChildrenMap(props.todos));
const subtreeStatsMap = computed(() => buildSubtreeStatsMap(childrenMap.value));
const EMPTY_STATS: SubtreeStats = { completed: 0, total: 0 };

function isExpanded(id: string): boolean {
  return Boolean(props.searching) || expandedIds.value.has(id);
}

function toggleExpand(id: string) {
  const next = new Set(expandedIds.value);
  if (next.has(id)) {
    next.delete(id);
  } else {
    next.add(id);
  }
  expandedIds.value = next;
}

function statsFor(id: string): SubtreeStats {
  return subtreeStatsMap.value.get(id) ?? EMPTY_STATS;
}

function openCreateSubtask(parent: Todo) {
  const next = new Set(expandedIds.value);
  next.add(parent.id);
  expandedIds.value = next;
  emit('openCreate', {
    parent_id: parent.id,
    kind: 'task',
    important: parent.important,
    urgent: parent.urgent,
    schedule: { kind: 'none' },
  });
}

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
  const sortKeys = new Map<string, number>();
  for (const todo of props.todos) {
    if (todo.parent_id && todosById.value.has(todo.parent_id)) continue;
    if (!showCompleted.value && todo.completed_at !== null) continue;
    if (
      useRecent &&
      !isInRecentScope(todo, next7Str) &&
      !hasMatchingDescendant(todo.id, childrenMap.value, (d) => isInRecentScope(d, next7Str))
    ) {
      continue;
    }
    sortKeys.set(todo.id, scheduleSortKey(todo));
    buckets[deriveQuadrant(todo)].push(todo);
  }
  for (const q of ['Q1', 'Q2', 'Q3', 'Q4'] as Quadrant[]) {
    buckets[q].sort((a, b) => {
      const ka = sortKeys.get(a.id) ?? Number.MAX_SAFE_INTEGER;
      const kb = sortKeys.get(b.id) ?? Number.MAX_SAFE_INTEGER;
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
  beginTodoDrag(e, todo.id);
}

function onDragEnd() {
  dragOverQuadrant.value = null;
  clearTodoDrag();
}

function onQuadrantDragOver(e: DragEvent, q: Quadrant) {
  if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
  dragOverQuadrant.value = q;
}

function onQuadrantDragLeave(e: DragEvent, q: Quadrant) {
  if (isLeavingContainer(e) && dragOverQuadrant.value === q) {
    dragOverQuadrant.value = null;
  }
}

function onDropQuadrant(e: DragEvent, q: Quadrant) {
  dragOverQuadrant.value = null;
  const todoId = readDraggedTodoId(e);
  clearTodoDrag();
  if (!todoId) return;
  emit('moveQuadrant', todoId, q);
}
</script>

<template>
  <div class="flex h-full flex-col gap-2">
    <div class="flex items-center justify-between gap-2 px-0.5 text-[11px] text-[var(--ink-muted)]">
      <div class="flex items-center gap-1.5">
        <div class="flex rounded-xl bg-[var(--recessed)] p-0.5">
          <button
            type="button"
            class="rounded-lg px-2 py-0.5 font-medium transition"
            :class="
              scope === 'recent' && !searching
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
            "
            :title="t('quadrant.scopeRecentTitle')"
            @click="scope = 'recent'"
          >
            {{ t('quadrant.scopeRecent') }}
          </button>
          <button
            type="button"
            class="rounded-lg px-2 py-0.5 font-medium transition"
            :class="
              scope === 'all' || searching
                ? 'bg-[var(--surface)] text-[var(--ink-strong)] shadow-[0_1px_2px_rgba(0,0,0,0.08)]'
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

      <label
        class="flex shrink-0 cursor-pointer items-center gap-1.5 select-none hover:text-[var(--ink)]"
        @click="showCompleted = !showCompleted"
      >
        <ToggleSwitch
          :model-value="showCompleted"
          size="sm"
          :aria-label="t('quadrant.showCompleted')"
          @click.stop
          @update:model-value="showCompleted = $event"
        />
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
        @dragover.prevent="onQuadrantDragOver($event, q.key)"
        @dragleave="onQuadrantDragLeave($event, q.key)"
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
            class="group relative flex min-w-0 cursor-grab flex-col rounded-xl border border-[var(--border)] bg-[var(--surface-soft)] px-2.5 py-2 text-xs shadow-[0_1px_2px_rgba(0,0,0,0.03)] transition hover:border-[var(--border-strong)] hover:bg-[var(--surface)] active:cursor-grabbing"
            @dragstart="onDragStart($event, todo)"
            @dragend="onDragEnd"
          >
            <div class="flex min-w-0 items-start gap-2">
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
                <div
                  v-if="scheduleLabel(todo) || todo.recurrence || statsFor(todo.id).total > 0"
                  class="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10px] text-[var(--ink-muted)]"
                >
                  <span v-if="scheduleLabel(todo)" class="tabular-nums truncate">
                    {{ scheduleLabel(todo) }}
                  </span>
                  <span
                    v-if="todo.recurrence"
                    class="inline-flex items-center gap-0.5 rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] text-[var(--ink-secondary)]"
                    :title="formatRecurrenceLabel(todo.recurrence, t)"
                  >
                    <Repeat class="h-2.5 w-2.5" />
                    <span>{{ formatRecurrenceLabel(todo.recurrence, t) }}</span>
                  </span>
                  <button
                    v-if="statsFor(todo.id).total > 0"
                    type="button"
                    class="inline-flex items-center gap-0.5 rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--ink-secondary)] transition hover:text-[var(--ink-strong)]"
                    :title="isExpanded(todo.id) ? t('subtask.collapse') : t('subtask.expand')"
                    @click.stop="toggleExpand(todo.id)"
                  >
                    <ChevronDown v-if="isExpanded(todo.id)" class="h-2.5 w-2.5" />
                    <ChevronRight v-else class="h-2.5 w-2.5" />
                    <span class="tabular-nums">{{ statsFor(todo.id).completed }}/{{ statsFor(todo.id).total }}</span>
                  </button>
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
                  class="hidden rounded-md p-0.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] group-hover:flex"
                  :title="t('subtask.add')"
                  @click.stop="openCreateSubtask(todo)"
                >
                  <Plus class="h-3.5 w-3.5" />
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
            </div>

            <SubtaskTree
              v-if="statsFor(todo.id).total > 0 && isExpanded(todo.id)"
              :parent-id="todo.id"
              :children-map="childrenMap"
              :subtree-stats-map="subtreeStatsMap"
              :expanded-ids="expandedIds"
              :auto-expand="Boolean(searching)"
              @toggle-expand="toggleExpand"
              @toggle-complete="(id, done) => emit('toggleComplete', id, done)"
              @open-create-subtask="openCreateSubtask"
              @edit="emit('edit', $event)"
              @delete="emit('delete', $event)"
            />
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
