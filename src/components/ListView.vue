<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, ChevronDown, ChevronRight, ExternalLink, Plus, Repeat, Trash2, Video } from 'lucide-vue-next';
import SubtaskTree from '@/components/SubtaskTree.vue';
import { openExternalUrl } from '@/api/tauri';
import { t } from '@/i18n';
import { beginTodoDrag, clearTodoDrag } from '@/utils/dragState';
import { formatRecurrenceLabel } from '@/utils/recurrence';
import {
  buildChildrenMap,
  buildSubtreeStatsMap,
  scheduleSortKey,
  type SubtreeStats,
} from '@/utils/todoTree';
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
  searching?: boolean;
}>();

const emit = defineEmits<{
  openCreate: [draft: Partial<CreateTodoInput>];
  toggleComplete: [id: string, completed: boolean];
  edit: [todo: Todo];
  delete: [id: string];
}>();

type GroupKey = 'overdue' | 'today' | 'tomorrow' | 'next7' | 'later' | 'unscheduled';
type ListFilterKey = 'recent' | GroupKey | 'all';

const activeFilter = ref<ListFilterKey>('recent');
const collapsedGroups = ref<Record<GroupKey, boolean>>({
  overdue: false,
  today: false,
  tomorrow: false,
  next7: false,
  later: true,
  unscheduled: true,
});
const completedExpanded = ref(false);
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

const GROUP_META = computed<Array<{ key: GroupKey; label: string; color: string }>>(() => [
  { key: 'overdue', label: t('list.overdue'), color: 'text-[#C5503B]' },
  { key: 'today', label: t('list.today'), color: 'text-[var(--accent-ink)]' },
  { key: 'tomorrow', label: t('list.tomorrow'), color: 'text-[var(--sage-ink)]' },
  { key: 'next7', label: t('list.next7'), color: 'text-[var(--ink-secondary)]' },
  { key: 'later', label: t('list.later'), color: 'text-[var(--ink-muted)]' },
  { key: 'unscheduled', label: t('list.unscheduled'), color: 'text-[var(--ink-muted)]' },
]);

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

const allGroups = computed(() => {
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

  const sortKeys = new Map<string, number>();
  for (const todo of props.todos) {
    if (todo.parent_id && todosById.value.has(todo.parent_id)) continue;
    if (todo.completed_at !== null) continue;
    sortKeys.set(todo.id, scheduleSortKey(todo));
    buckets[classifyTodo(todo, todayStr, tomorrowStr, next7Str)].push(todo);
  }

  for (const key of Object.keys(buckets) as GroupKey[]) {
    buckets[key].sort((a, b) => {
      const ta = sortKeys.get(a.id) ?? Number.MAX_SAFE_INTEGER;
      const tb = sortKeys.get(b.id) ?? Number.MAX_SAFE_INTEGER;
      if (ta !== tb) return ta - tb;
      const qa = quadrantRank(deriveQuadrant(a));
      const qb = quadrantRank(deriveQuadrant(b));
      if (qa !== qb) return qa - qb;
      return b.created_at - a.created_at;
    });
  }

  return GROUP_META.value.map((meta) => ({ ...meta, items: buckets[meta.key] }));
});

const groupCountMap = computed(() => {
  const map: Record<GroupKey, number> = {
    overdue: 0,
    today: 0,
    tomorrow: 0,
    next7: 0,
    later: 0,
    unscheduled: 0,
  };
  for (const g of allGroups.value) {
    map[g.key] = g.items.length;
  }
  return map;
});

const filterPills = computed<Array<{ key: ListFilterKey; label: string; count: number }>>(() => {
  const counts = groupCountMap.value;
  const recentCount = counts.overdue + counts.today + counts.tomorrow;
  const totalCount =
    counts.overdue +
    counts.today +
    counts.tomorrow +
    counts.next7 +
    counts.later +
    counts.unscheduled;

  const pills: Array<{ key: ListFilterKey; label: string; count: number }> = [
    { key: 'recent', label: t('list.filterRecent'), count: recentCount },
    { key: 'today', label: t('list.today'), count: counts.today },
  ];

  const optional: Array<{ key: GroupKey; label: string }> = [
    { key: 'overdue', label: t('list.overdue') },
    { key: 'tomorrow', label: t('list.tomorrow') },
    { key: 'next7', label: t('list.next7') },
    { key: 'later', label: t('list.later') },
    { key: 'unscheduled', label: t('list.unscheduled') },
  ];

  for (const item of optional) {
    if (counts[item.key] > 0 || activeFilter.value === item.key) {
      pills.push({ key: item.key, label: item.label, count: counts[item.key] });
    }
  }

  pills.push({ key: 'all', label: t('list.filterAll'), count: totalCount });
  return pills;
});

const activeGroups = computed(() => {
  const effectiveFilter: ListFilterKey = props.searching ? 'all' : activeFilter.value;
  return allGroups.value.filter((g) => {
    if (g.items.length === 0) return false;
    if (effectiveFilter === 'all') return true;
    if (effectiveFilter === 'recent') {
      return g.key === 'overdue' || g.key === 'today' || g.key === 'tomorrow';
    }
    return g.key === effectiveFilter;
  });
});

function isGroupCollapsed(key: GroupKey): boolean {
  if (props.searching) return false;
  if (activeFilter.value !== 'all') return false;
  return collapsedGroups.value[key];
}

function toggleGroupCollapsed(key: GroupKey) {
  if (activeFilter.value !== 'all' || props.searching) return;
  collapsedGroups.value[key] = !collapsedGroups.value[key];
}

const completedTodos = computed(() =>
  props.todos
    .filter((t) => (!t.parent_id || !todosById.value.has(t.parent_id)) && t.completed_at !== null)
    .sort((a, b) => (b.completed_at ?? 0) - (a.completed_at ?? 0)),
);

function onDragStart(e: DragEvent, todo: Todo) {
  beginTodoDrag(e, todo.id);
}

function onDragEnd() {
  clearTodoDrag();
}

function scheduleBadge(todo: Todo): string | null {
  if (todo.schedule.kind === 'none') return null;
  if (todo.schedule.kind === 'all_day') return todo.schedule.start_date.slice(5);
  return formatTimeHm(todo.schedule.start_at);
}
</script>

<template>
  <div class="flex h-full flex-col gap-2.5">
    <div class="flex items-center justify-between gap-2">
      <div class="no-scrollbar flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
        <button
          v-for="pill in filterPills"
          :key="pill.key"
          type="button"
          class="flex shrink-0 items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-medium transition"
          :class="
            activeFilter === pill.key && !searching
              ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
              : 'bg-[var(--surface-soft)] text-[var(--ink-secondary)] hover:bg-[var(--surface)] hover:text-[var(--ink-strong)]'
          "
          @click="activeFilter = pill.key"
        >
          <span>{{ pill.label }}</span>
          <span class="tabular-nums text-[10px] opacity-75">{{ pill.count }}</span>
        </button>
      </div>
      <button
        type="button"
        class="flex shrink-0 items-center gap-1 rounded-xl bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)]"
        @click="emit('openCreate', { kind: 'task', schedule: { kind: 'none' } })"
      >
        <Plus class="h-3.5 w-3.5" />
        <span>{{ t('list.newTodo') }}</span>
      </button>
    </div>

    <div class="min-h-0 flex-1 space-y-3 overflow-x-hidden overflow-y-auto pr-1">
      <section v-for="group in activeGroups" :key="group.key" class="space-y-1.5">
        <button
          type="button"
          class="flex w-full items-center justify-between px-1 text-[11px] font-semibold"
          :class="[group.color, activeFilter === 'all' && !searching ? 'cursor-pointer hover:opacity-80' : 'cursor-default']"
          @click="toggleGroupCollapsed(group.key)"
        >
          <span class="flex items-center gap-1">
            <template v-if="activeFilter === 'all' && !searching">
              <ChevronRight v-if="isGroupCollapsed(group.key)" class="h-3 w-3" />
              <ChevronDown v-else class="h-3 w-3" />
            </template>
            <span>{{ group.label }}</span>
          </span>
          <span class="tabular-nums text-[var(--ink-muted)]">{{ group.items.length }}</span>
        </button>

        <ul v-if="!isGroupCollapsed(group.key)" class="space-y-1.5">
          <li
            v-for="todo in group.items"
            :key="todo.id"
            draggable="true"
            class="group flex min-w-0 cursor-grab flex-col rounded-xl border border-[var(--border)] bg-[var(--surface-soft)] px-2.5 py-2 text-xs transition hover:border-[var(--border-strong)] hover:bg-[var(--surface)] active:cursor-grabbing"
            @dragstart="onDragStart($event, todo)"
            @dragend="onDragEnd"
          >
            <div class="flex min-w-0 items-center gap-2">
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
              <button
                v-if="statsFor(todo.id).total > 0"
                type="button"
                class="flex shrink-0 items-center gap-0.5 rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--ink-secondary)] transition hover:text-[var(--ink-strong)]"
                :title="isExpanded(todo.id) ? t('subtask.collapse') : t('subtask.expand')"
                @click.stop="toggleExpand(todo.id)"
              >
                <ChevronDown v-if="isExpanded(todo.id)" class="h-2.5 w-2.5" />
                <ChevronRight v-else class="h-2.5 w-2.5" />
                <span class="tabular-nums">{{ statsFor(todo.id).completed }}/{{ statsFor(todo.id).total }}</span>
              </button>
              <span
                v-if="todo.recurrence"
                class="inline-flex shrink-0 items-center gap-0.5 rounded-md bg-[var(--recessed)] px-1.5 py-0.5 text-[10px] text-[var(--ink-secondary)]"
                :title="formatRecurrenceLabel(todo.recurrence, t)"
              >
                <Repeat class="h-2.5 w-2.5" />
                <span>{{ formatRecurrenceLabel(todo.recurrence, t) }}</span>
              </span>
              <span v-if="scheduleBadge(todo)" class="tabular-nums shrink-0 text-[10px] text-[var(--ink-muted)]">
                {{ scheduleBadge(todo) }}
              </span>
              <button
                v-if="todo.link"
                type="button"
                class="shrink-0 rounded p-0.5 text-[var(--accent)] opacity-80 transition hover:bg-[var(--accent-soft)] hover:opacity-100"
                :title="t('quadrant.openLink', { url: todo.link })"
                @click.stop="openExternalUrl(todo.link)"
              >
                <ExternalLink class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="hidden shrink-0 rounded p-0.5 text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] group-hover:flex"
                :title="t('subtask.add')"
                @click.stop="openCreateSubtask(todo)"
              >
                <Plus class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="hidden shrink-0 text-[var(--ink-faint)] transition hover:text-[#C5503B] group-hover:flex"
                :title="t('quadrant.delete')"
                @click="emit('delete', todo.id)"
              >
                <Trash2 class="h-3.5 w-3.5" />
              </button>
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
        </ul>
      </section>

      <p v-if="activeGroups.length === 0" class="py-10 text-center text-xs text-[var(--ink-muted)]">
        {{ t('list.empty') }}
      </p>

      <section v-if="completedTodos.length > 0" class="border-t border-[var(--border)] pt-2.5">
        <button
          type="button"
          class="flex w-full items-center gap-1 px-1 py-1 text-[11px] font-medium text-[var(--ink-muted)] hover:text-[var(--ink)]"
          @click="completedExpanded = !completedExpanded"
        >
          <ChevronDown v-if="completedExpanded" class="h-3.5 w-3.5" />
          <ChevronRight v-else class="h-3.5 w-3.5" />
          <span>{{ t('list.completed', { count: completedTodos.length }) }}</span>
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
              :title="todo.title"
              @click="emit('edit', todo)"
            >
              {{ todo.title }}
            </span>
            <button
              type="button"
              class="hidden text-[var(--ink-faint)] hover:text-[#C5503B] group-hover:flex"
              :title="t('quadrant.delete')"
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
