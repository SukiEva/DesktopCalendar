<script setup lang="ts">
import { nextTick, ref } from 'vue';
import { HelpCircle } from 'lucide-vue-next';

const props = defineProps<{
  text: string;
  align?: 'left' | 'center' | 'right';
}>();

const triggerRef = ref<HTMLElement | null>(null);
const tipRef = ref<HTMLElement | null>(null);
const visible = ref(false);
const posStyle = ref<Record<string, string>>({});

async function show() {
  visible.value = true;
  await nextTick();
  updatePosition();
}

function hide() {
  visible.value = false;
}

function updatePosition() {
  const trigger = triggerRef.value;
  if (!trigger) return;
  const rect = trigger.getBoundingClientRect();
  const tipWidth = tipRef.value?.offsetWidth ?? 232;
  const tipHeight = tipRef.value?.offsetHeight ?? 64;
  const margin = 10;
  const gap = 8;

  let left: number;
  if (props.align === 'right') {
    left = rect.right - tipWidth;
  } else if (props.align === 'center') {
    left = rect.left + rect.width / 2 - tipWidth / 2;
  } else {
    left = rect.left - 8;
  }
  left = Math.max(margin, Math.min(window.innerWidth - tipWidth - margin, left));

  // Prefer above; if not enough room above, flip below
  const showBelow = rect.top - tipHeight - gap < margin;
  const top = showBelow ? rect.bottom + gap : rect.top - tipHeight - gap;

  posStyle.value = {
    left: `${Math.round(left)}px`,
    top: `${Math.round(Math.max(margin, top))}px`,
  };
}
</script>

<template>
  <span
    ref="triggerRef"
    class="inline-flex items-center align-middle"
    @mouseenter="show"
    @mouseleave="hide"
    @focusin="show"
    @focusout="hide"
  >
    <button
      type="button"
      tabindex="-1"
      class="inline-flex items-center justify-center rounded-full p-0.5 text-[var(--ink-muted)] transition hover:text-[var(--accent)] focus:outline-none"
      :aria-label="text"
    >
      <HelpCircle class="h-3.5 w-3.5" />
    </button>

    <Teleport to="body">
      <div
        v-if="visible"
        ref="tipRef"
        role="tooltip"
        class="pointer-events-none fixed z-[9999] w-60 rounded-xl border border-[var(--border-strong)] bg-[var(--surface)] px-3 py-2 text-[11px] leading-relaxed font-normal text-[var(--ink-secondary)] shadow-xl"
        :style="posStyle"
      >
        {{ text }}
      </div>
    </Teleport>
  </span>
</template>
