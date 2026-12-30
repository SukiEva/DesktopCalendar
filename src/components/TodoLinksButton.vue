<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue';
import { ExternalLink, Link2 } from 'lucide-vue-next';
import { openExternalUrl } from '@/api/tauri';
import { t } from '@/i18n';
import { formatLinkLabel, type TodoLink } from '@/types/domain';

const props = withDefaults(
  defineProps<{
    links: TodoLink[];
    size?: 'xs' | 'sm';
  }>(),
  {
    size: 'sm',
  },
);

const triggerRef = ref<HTMLButtonElement | null>(null);
const popoverRef = ref<HTMLDivElement | null>(null);
const open = ref(false);
const pos = ref({ top: 0, left: 0 });

const cleanLinks = computed(() =>
  props.links.filter((l) => l && typeof l.url === 'string' && l.url.trim().length > 0),
);

const singleTitle = computed(() => {
  const first = cleanLinks.value[0];
  if (!first) return '';
  return first.label?.trim()
    ? `${first.label.trim()} · ${first.url}`
    : t('quadrant.openLink', { url: first.url });
});

function closePopover() {
  open.value = false;
  window.removeEventListener('mousedown', handleOutsideClick, true);
  window.removeEventListener('keydown', handleKeydown);
  window.removeEventListener('scroll', closePopover, true);
}

function handleOutsideClick(e: MouseEvent) {
  const target = e.target as Node | null;
  if (!target) return;
  if (triggerRef.value?.contains(target) || popoverRef.value?.contains(target)) {
    return;
  }
  closePopover();
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    closePopover();
  }
}

function handleClick() {
  if (cleanLinks.value.length === 0) return;
  if (cleanLinks.value.length === 1) {
    void openExternalUrl(cleanLinks.value[0].url);
    return;
  }
  if (open.value) {
    closePopover();
    return;
  }
  const rect = triggerRef.value?.getBoundingClientRect();
  if (rect) {
    const menuWidth = 240;
    const estHeight = Math.min(cleanLinks.value.length * 42 + 16, 260);
    let left = rect.right - menuWidth;
    if (left < 8) left = Math.min(rect.left, window.innerWidth - menuWidth - 8);
    if (left + menuWidth > window.innerWidth - 8) left = window.innerWidth - menuWidth - 8;
    let top = rect.bottom + 4;
    if (top + estHeight > window.innerHeight - 8) {
      top = Math.max(8, rect.top - estHeight - 4);
    }
    pos.value = { top, left };
  }
  open.value = true;
  window.addEventListener('mousedown', handleOutsideClick, true);
  window.addEventListener('keydown', handleKeydown);
  window.addEventListener('scroll', closePopover, true);
}

function openItem(url: string) {
  closePopover();
  void openExternalUrl(url);
}

onUnmounted(() => {
  closePopover();
});
</script>

<template>
  <button
    v-if="cleanLinks.length > 0"
    ref="triggerRef"
    type="button"
    class="inline-flex shrink-0 items-center gap-0.5 rounded text-[var(--accent)] transition hover:bg-[var(--accent-soft)]"
    :class="size === 'xs' ? 'px-0.5 py-0.5' : 'p-0.5'"
    :title="cleanLinks.length === 1 ? singleTitle : t('links.multiTitle', { count: cleanLinks.length })"
    @click.stop="handleClick"
  >
    <Link2 :class="size === 'xs' ? 'h-2.5 w-2.5' : 'h-3 w-3'" />
    <span
      v-if="cleanLinks.length > 1"
      class="tabular-nums font-semibold leading-none"
      :class="size === 'xs' ? 'text-[9px]' : 'text-[10px]'"
    >
      {{ cleanLinks.length }}
    </span>
  </button>

  <Teleport to="body">
    <div
      v-if="open"
      ref="popoverRef"
      class="fixed z-[90] w-60 max-h-64 overflow-y-auto rounded-xl border border-[var(--border-strong)] bg-[var(--surface)] p-1.5 shadow-xl"
      :style="{ top: `${pos.top}px`, left: `${pos.left}px` }"
      @click.stop
    >
      <button
        v-for="(item, idx) in cleanLinks"
        :key="`${item.url}-${idx}`"
        type="button"
        class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition hover:bg-[var(--recessed)]"
        :title="item.url"
        @click="openItem(item.url)"
      >
        <ExternalLink class="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-1.5">
            <span class="truncate text-xs font-medium text-[var(--ink-strong)]">
              {{ formatLinkLabel(item) }}
            </span>
            <span
              v-if="item.is_primary"
              class="shrink-0 rounded bg-[var(--accent-soft)] px-1 py-0.5 text-[9px] font-medium text-[var(--accent-ink)]"
            >
              {{ t('links.defaultBadge') }}
            </span>
          </div>
          <div class="truncate text-[10px] text-[var(--ink-muted)]">
            {{ item.url }}
          </div>
        </div>
      </button>
    </div>
  </Teleport>
</template>
