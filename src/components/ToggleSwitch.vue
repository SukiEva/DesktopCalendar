<script setup lang="ts">
const props = withDefaults(
  defineProps<{
    modelValue: boolean;
    size?: 'sm' | 'md';
    disabled?: boolean;
    ariaLabel?: string;
    title?: string;
  }>(),
  {
    size: 'md',
    disabled: false,
    ariaLabel: undefined,
    title: undefined,
  },
);

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
}>();

function toggle() {
  if (props.disabled) return;
  emit('update:modelValue', !props.modelValue);
}
</script>

<template>
  <button
    type="button"
    role="switch"
    :aria-checked="modelValue"
    :aria-label="ariaLabel"
    :title="title"
    :disabled="disabled"
    class="relative inline-flex shrink-0 cursor-pointer items-center rounded-full transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-50"
    :class="[
      size === 'sm' ? 'h-4 w-7' : 'h-5 w-9',
      modelValue ? 'bg-[var(--accent)]' : 'bg-[var(--border-strong)]',
    ]"
    @click="toggle"
  >
    <span
      class="inline-block rounded-full bg-white shadow-xs transition-transform"
      :class="[
        size === 'sm' ? 'h-3 w-3' : 'h-3.5 w-3.5',
        size === 'sm'
          ? modelValue
            ? 'translate-x-[14px]'
            : 'translate-x-[2px]'
          : modelValue
            ? 'translate-x-[18px]'
            : 'translate-x-[3px]',
      ]"
    />
  </button>
</template>
