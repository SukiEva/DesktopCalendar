<script setup lang="ts">
import { computed } from 'vue';
import {
  Check,
  ChevronDown,
  ChevronRight,
  ExternalLink,
  Plus,
  Repeat,
  Trash2,
  Video,
} from 'lucide-vue-next';
import { openExternalUrl } from '@/api/tauri';
import { t } from '@/i18n';
import { beginTodoDrag, clearTodoDrag } from '@/utils/dragState';
import { formatRecurrenceLabel } from '@/utils/recurrence';
import { getSubtreeStats, type SubtreeStats } from '@/utils/todoTree';
import { formatTimeHm, type Todo } from '@/types/domain';

defineOptions({ name: 'SubtaskTree' });

const props = withDefaults(
  defineProps<{
    parentId: string;
    childrenMap: Map<string, Todo[]>;
    subtreeStatsMap?: Map<string, SubtreeStats>;
    expandedIds: Set<string>;
    autoExpand?: boolean;
    depth?: number;
  }>(),
  {
    autoExpand: false,
    depth: 1,
  },
);

const emit = defineEmits<{
  toggleExpand: [id: string];
  toggleComplete: [id: string, completed: boolean];
  openCreateSubtask: [parent: Todo];
  edit: [todo: Todo];
  delete: [id: string];
}>();

const children = computed(() => props.childrenMap.get(props.parentId) ?? []);

function isExpanded(id: string): boolean {
  return props.autoExpand || props.expandedIds.has(id);
}

const EMPTY_STATS: SubtreeStats = { completed: 0, total: 0 };

function statsFor(id: string): SubtreeStats {
  if (props.subtreeStatsMap) {
    return props.subtreeStatsMap.get(id) ?? EMPTY_STATS;
  }
  return getSubtreeStats(id, props.childrenMap);
}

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

function onDragStart(e: DragEvent, todo: Todo) {
  e.stopPropagation();
  beginTodoDrag(e, todo.id);
}

function onDragEnd(e: DragEvent) {
  e.stopPropagation();
  clearTodoDrag();
}
</script>

<template>
  <ul
    v-if="children.length > 0"
    class="mt-1 space-y-1 border-l border-[var(--border)] pl-2"
  >
    <li
      v-for="item in children"
      :key="item.id"
      draggable="true"
      class="min-w-0"
      @dragstart="onDragStart($event, item)"
      @dragend="onDragEnd"
    >
      <div
        class="group/sub flex min-w-0 cursor-grab items-center gap-1.5 rounded-lg px-1.5 py-1 text-[11px] transition hover:bg-[var(--recessed)] active:cursor-grabbing"
      >
        <button
          type="button"
          class="flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full border transition"
          :class="
            item.completed_at
              ? 'border-[var(--accent)] bg-[var(--accent)] text-white'
              : 'border-[var(--border-strong)] hover:border-[var(--accent)]'
          "
          @click.stop="emit('toggleComplete', item.id, item.completed_at === null)"
        >
          <Check v-if="item.completed_at" class="h-2 w-2 stroke-[3]" />
        </button>

        <button
          v-if="statsFor(item.id).total > 0"
          type="button"
          class="flex shrink-0 items-center gap-0.5 rounded px-1 py-0.5 text-[10px] font-medium text-[var(--ink-muted)] transition hover:bg-[var(--surface)] hover:text-[var(--ink-strong)]"
          :title="isExpanded(item.id) ? t('subtask.collapse') : t('subtask.expand')"
          @click.stop="emit('toggleExpand', item.id)"
        >
          <ChevronDown v-if="isExpanded(item.id)" class="h-2.5 w-2.5" />
          <ChevronRight v-else class="h-2.5 w-2.5" />
          <span class="tabular-nums">{{ statsFor(item.id).completed }}/{{ statsFor(item.id).total }}</span>
        </button>

        <Video v-if="item.kind === 'meeting'" class="h-3 w-3 shrink-0 text-[var(--accent)]" />

        <span
          class="min-w-0 flex-1 cursor-pointer truncate leading-snug"
          :class="item.completed_at ? 'text-[var(--ink-muted)] line-through' : 'text-[var(--ink)]'"
          :title="item.title"
          @click.stop="emit('edit', item)"
        >
          {{ item.title }}
        </span>

        <Repeat
          v-if="item.recurrence"
          class="h-2.5 w-2.5 shrink-0 text-[var(--ink-muted)]"
          :title="formatRecurrenceLabel(item.recurrence, t)"
        />
        <span
          v-if="scheduleLabel(item)"
          class="tabular-nums shrink-0 text-[10px] text-[var(--ink-muted)]"
        >
          {{ scheduleLabel(item) }}
        </span>

        <div class="flex shrink-0 items-center gap-0.5">
          <button
            v-if="item.link"
            type="button"
            class="rounded p-0.5 text-[var(--accent)] opacity-80 transition hover:bg-[var(--accent-soft)] hover:opacity-100"
            :title="t('quadrant.openLink', { url: item.link })"
            @click.stop="openExternalUrl(item.link)"
          >
            <ExternalLink class="h-3 w-3" />
          </button>

          <button
            type="button"
            class="hidden rounded p-0.5 text-[var(--ink-muted)] transition hover:bg-[var(--surface)] hover:text-[var(--ink-strong)] group-hover/sub:flex"
            :title="t('subtask.add')"
            @click.stop="emit('openCreateSubtask', item)"
          >
            <Plus class="h-3 w-3" />
          </button>

          <button
            type="button"
            class="hidden rounded p-0.5 text-[var(--ink-faint)] transition hover:text-[#C5503B] group-hover/sub:flex"
            :title="t('quadrant.delete')"
            @click.stop="emit('delete', item.id)"
          >
            <Trash2 class="h-3 w-3" />
          </button>
        </div>
      </div>

      <SubtaskTree
        v-if="statsFor(item.id).total > 0 && isExpanded(item.id)"
        :parent-id="item.id"
        :children-map="childrenMap"
        :subtree-stats-map="subtreeStatsMap"
        :expanded-ids="expandedIds"
        :auto-expand="autoExpand"
        :depth="depth + 1"
        @toggle-expand="emit('toggleExpand', $event)"
        @toggle-complete="(id, done) => emit('toggleComplete', id, done)"
        @open-create-subtask="emit('openCreateSubtask', $event)"
        @edit="emit('edit', $event)"
        @delete="emit('delete', $event)"
      />
    </li>
  </ul>
</template>
