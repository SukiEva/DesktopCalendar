<script setup lang="ts">
import { HelpCircle } from 'lucide-vue-next';

defineProps<{
  text: string;
  align?: 'left' | 'center' | 'right';
}>();
</script>

<template>
  <span class="group/tip relative inline-flex items-center align-middle">
    <button
      type="button"
      tabindex="-1"
      class="inline-flex items-center justify-center rounded-full p-0.5 text-[var(--ink-muted)] transition hover:text-[var(--accent)] focus:outline-none"
      :aria-label="text"
    >
      <HelpCircle class="h-3.5 w-3.5" />
    </button>
    <span
      role="tooltip"
      class="pointer-events-none invisible absolute bottom-full z-50 mb-1.5 w-56 rounded-xl border border-[var(--border-strong)] bg-[var(--surface)] px-2.5 py-2 text-[11px] leading-relaxed font-normal text-[var(--ink-secondary)] opacity-0 shadow-lg transition duration-150 group-hover/tip:visible group-hover/tip:opacity-100 group-focus-within/tip:visible group-focus-within/tip:opacity-100"
      :class="
        align === 'right'
          ? 'right-0'
          : align === 'center'
            ? 'left-1/2 -translate-x-1/2'
            : 'left-0'
      "
    >
      {{ text }}
    </span>
  </span>
</template>
