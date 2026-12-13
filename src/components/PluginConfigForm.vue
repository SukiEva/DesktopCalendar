<script setup lang="ts">
import { computed, ref } from 'vue';
import { ChevronDown, ChevronUp, Play, RefreshCw } from 'lucide-vue-next';
import InfoTooltip from '@/components/InfoTooltip.vue';
import ToggleSwitch from '@/components/ToggleSwitch.vue';
import { testPluginSource } from '@/api/tauri';
import { t } from '@/i18n';
import {
  SECRET_MASK_SENTINEL,
  type ConfigFieldOption,
  type ConfigFieldSchema,
  type Locale,
  type PluginManifest,
  type PluginPreviewItem,
  type PluginTestRunOutput,
} from '@/types/domain';

const props = defineProps<{
  manifest: PluginManifest;
  locale: Locale;
  modelValue: Record<string, unknown>;
  windowPastDays: number;
  windowFutureDays: number;
  allowInsecureTls: boolean;
  sourceId?: string;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: Record<string, unknown>];
  'update:windowPastDays': [value: number];
  'update:windowFutureDays': [value: number];
  'update:allowInsecureTls': [value: boolean];
}>();

const showAdvanced = ref(false);
const testing = ref(false);
const testResult = ref<PluginTestRunOutput | null>(null);
const showTestLogs = ref(false);

const fields = computed(() => props.manifest.configSchema ?? []);

function fieldLabel(f: ConfigFieldSchema): string {
  return props.locale === 'en-US' && f.labelEn ? f.labelEn : f.label;
}

function fieldPlaceholder(f: ConfigFieldSchema): string {
  return props.locale === 'en-US' && f.placeholderEn ? f.placeholderEn : (f.placeholder ?? '');
}

function fieldDesc(f: ConfigFieldSchema): string {
  return props.locale === 'en-US' && f.descriptionEn ? f.descriptionEn : (f.description ?? '');
}

function optionLabel(opt: ConfigFieldOption): string {
  return props.locale === 'en-US' && opt.labelEn ? opt.labelEn : opt.label;
}

function isSecretMasked(key: string): boolean {
  return props.modelValue[key] === SECRET_MASK_SENTINEL;
}

function displayTextValue(key: string): string {
  const val = props.modelValue[key];
  if (val === SECRET_MASK_SENTINEL || val === undefined || val === null) {
    return '';
  }
  return String(val);
}

function updateField(key: string, value: unknown) {
  emit('update:modelValue', {
    ...props.modelValue,
    [key]: value,
  });
}

function handleSecretInput(key: string, nextVal: string) {
  // If user clears the box while it was previously saved, keep sentinel unless they explicitly click Clear
  if (nextVal === '' && isSecretMasked(key)) {
    return;
  }
  updateField(key, nextVal);
}

function clearSecretField(key: string) {
  updateField(key, null);
}

function formatPreviewSchedule(item: PluginPreviewItem): string {
  if (item.schedule.kind === 'none') return '—';
  if (item.schedule.kind === 'all_day') {
    return item.schedule.start_date === item.schedule.end_date
      ? item.schedule.start_date
      : `${item.schedule.start_date} ~ ${item.schedule.end_date}`;
  }
  const start = new Date(item.schedule.start_at * 1000);
  const datePart = `${start.getMonth() + 1}/${start.getDate()} ${String(start.getHours()).padStart(2, '0')}:${String(start.getMinutes()).padStart(2, '0')}`;
  if (item.schedule.end_at) {
    const end = new Date(item.schedule.end_at * 1000);
    return `${datePart}-${String(end.getHours()).padStart(2, '0')}:${String(end.getMinutes()).padStart(2, '0')}`;
  }
  return datePart;
}

async function handleRunTest() {
  testing.value = true;
  testResult.value = null;
  try {
    testResult.value = await testPluginSource({
      pluginId: props.manifest.id,
      sourceId: props.sourceId,
      pluginConfig: props.modelValue,
      windowPastDays: props.windowPastDays,
      windowFutureDays: props.windowFutureDays,
      allowInsecureTls: props.allowInsecureTls,
    });
    if (!testResult.value.ok && testResult.value.logs.length > 0) {
      showTestLogs.value = true;
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    testResult.value = {
      ok: false,
      message: msg,
      usedDryRunSync: false,
      mode: null,
      totalItems: 0,
      previewItems: [],
      logs: [],
    };
  } finally {
    testing.value = false;
  }
}
</script>

<template>
  <div class="space-y-2.5">
    <!-- Dynamic fields from manifest.configSchema -->
    <div v-for="field in fields" :key="field.key" class="space-y-1">
      <div v-if="field.type === 'boolean'" class="flex items-center justify-between gap-2 py-0.5">
        <span class="flex items-center gap-1 text-[11px] font-medium text-[var(--ink)]">
          <span>{{ fieldLabel(field) }}</span>
          <InfoTooltip v-if="fieldDesc(field)" :text="fieldDesc(field)" />
        </span>
        <ToggleSwitch
          :model-value="Boolean(modelValue[field.key])"
          size="sm"
          :aria-label="fieldLabel(field)"
          @update:model-value="updateField(field.key, $event)"
        />
      </div>

      <template v-else>
        <div class="flex items-center justify-between gap-2">
          <label class="flex items-center gap-1 text-[11px] font-medium text-[var(--ink-secondary)]">
            <span>{{ fieldLabel(field) }}</span>
            <span v-if="field.required" class="text-[#C5503B]">*</span>
            <InfoTooltip v-if="fieldDesc(field)" :text="fieldDesc(field)" />
          </label>
          <button
            v-if="field.type === 'secret' && isSecretMasked(field.key)"
            type="button"
            class="text-[10px] text-[var(--ink-muted)] underline transition hover:text-[#C5503B]"
            @click="clearSecretField(field.key)"
          >
            {{ t('settings.pluginSecretClear') }}
          </button>
        </div>

        <input
          v-if="field.type === 'string'"
          :value="displayTextValue(field.key)"
          type="text"
          :required="field.required"
          :placeholder="fieldPlaceholder(field)"
          class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
          @input="updateField(field.key, ($event.target as HTMLInputElement).value)"
        />

        <input
          v-else-if="field.type === 'secret'"
          :value="displayTextValue(field.key)"
          type="password"
          autocomplete="off"
          :required="field.required && !isSecretMasked(field.key)"
          :placeholder="
            isSecretMasked(field.key)
              ? t('settings.pluginSecretSaved')
              : fieldPlaceholder(field)
          "
          class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
          @input="handleSecretInput(field.key, ($event.target as HTMLInputElement).value)"
        />

        <input
          v-else-if="field.type === 'number'"
          :value="modelValue[field.key] ?? ''"
          type="number"
          :required="field.required"
          :placeholder="fieldPlaceholder(field)"
          class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
          @input="updateField(field.key, Number(($event.target as HTMLInputElement).value))"
        />

        <select
          v-else-if="field.type === 'select'"
          :value="displayTextValue(field.key)"
          :required="field.required"
          class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
          @change="updateField(field.key, ($event.target as HTMLSelectElement).value)"
        >
          <option v-for="opt in field.options ?? []" :key="opt.value" :value="opt.value">
            {{ optionLabel(opt) }}
          </option>
        </select>

        <textarea
          v-else-if="field.type === 'textarea'"
          :value="displayTextValue(field.key)"
          rows="2"
          :required="field.required"
          :placeholder="fieldPlaceholder(field)"
          class="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs text-[var(--ink)] outline-none transition focus:border-[var(--accent)]"
          @input="updateField(field.key, ($event.target as HTMLTextAreaElement).value)"
        />
      </template>
    </div>

    <!-- Collapsible Advanced Options -->
    <div class="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-2">
      <button
        type="button"
        class="flex w-full items-center justify-between text-[11px] font-medium text-[var(--ink-secondary)]"
        @click="showAdvanced = !showAdvanced"
      >
        <span>{{ t('settings.pluginAdvanced') }}</span>
        <ChevronUp v-if="showAdvanced" class="h-3.5 w-3.5 text-[var(--ink-muted)]" />
        <ChevronDown v-else class="h-3.5 w-3.5 text-[var(--ink-muted)]" />
      </button>

      <div v-if="showAdvanced" class="mt-2 space-y-2 border-t border-[var(--border)] pt-2">
        <div class="grid grid-cols-2 gap-2">
          <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
            <span>{{ t('settings.pluginWindowPast') }}</span>
            <input
              :value="windowPastDays"
              type="number"
              min="0"
              max="365"
              class="w-full rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-1 text-xs text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              @input="emit('update:windowPastDays', Math.max(0, Number(($event.target as HTMLInputElement).value) || 0))"
            />
          </label>
          <label class="space-y-1 text-[11px] text-[var(--ink-secondary)]">
            <span>{{ t('settings.pluginWindowFuture') }}</span>
            <input
              :value="windowFutureDays"
              type="number"
              min="0"
              max="365"
              class="w-full rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-1 text-xs text-[var(--ink)] outline-none focus:border-[var(--accent)]"
              @input="emit('update:windowFutureDays', Math.max(0, Number(($event.target as HTMLInputElement).value) || 0))"
            />
          </label>
        </div>

        <div class="flex items-center justify-between gap-2">
          <span class="flex items-center gap-1 text-[11px] text-[var(--ink-secondary)]">
            <span>{{ t('settings.pluginAllowInsecureTls') }}</span>
            <InfoTooltip :text="t('settings.pluginAllowInsecureTlsTip')" />
          </span>
          <ToggleSwitch
            :model-value="allowInsecureTls"
            size="sm"
            :aria-label="t('settings.pluginAllowInsecureTls')"
            @update:model-value="emit('update:allowInsecureTls', $event)"
          />
        </div>
      </div>
    </div>

    <!-- Dry-run Test / Preview Action -->
    <div class="flex items-center justify-between gap-2">
      <button
        type="button"
        :disabled="testing"
        class="flex items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--ink)] transition hover:border-[var(--accent-border)] hover:text-[var(--accent)] disabled:opacity-50"
        @click="handleRunTest"
      >
        <RefreshCw v-if="testing" class="h-3 w-3 animate-spin" />
        <Play v-else class="h-3 w-3" />
        <span>{{ testing ? t('settings.pluginTesting') : t('settings.pluginTestBtn') }}</span>
      </button>
    </div>

    <!-- Test Result Preview & Logs -->
    <div
      v-if="testResult"
      class="space-y-2 rounded-xl border p-2.5 text-[11px]"
      :class="
        testResult.ok
          ? 'border-[var(--sage-border)] bg-[var(--sage-soft)] text-[var(--sage-ink)]'
          : 'border-[#C5503B]/35 bg-[#C5503B]/10 text-[#C5503B]'
      "
    >
      <div class="font-medium">
        {{
          testResult.ok
            ? t('settings.pluginTestOk', { msg: testResult.message })
            : t('settings.pluginTestFail', { msg: testResult.message })
        }}
      </div>

      <div v-if="testResult.previewItems.length > 0" class="space-y-1">
        <div class="text-[10px] opacity-80">
          {{
            t('settings.pluginPreviewHeading', {
              shown: testResult.previewItems.length,
              total: testResult.totalItems,
            })
          }}
        </div>
        <div
          v-for="item in testResult.previewItems"
          :key="item.external_id"
          class="flex items-center justify-between gap-2 rounded-lg bg-[var(--surface)] px-2 py-1 text-[var(--ink)]"
        >
          <span class="truncate font-medium">{{ item.title }}</span>
          <span class="shrink-0 font-mono text-[10px] text-[var(--ink-muted)]">
            {{ formatPreviewSchedule(item) }}
          </span>
        </div>
      </div>

      <div v-if="testResult.logs.length > 0">
        <button
          type="button"
          class="text-[10px] underline opacity-85 hover:opacity-100"
          @click="showTestLogs = !showTestLogs"
        >
          {{ t('settings.pluginLogsHeading', { count: testResult.logs.length }) }}
        </button>
        <div
          v-if="showTestLogs"
          class="mt-1 max-h-28 space-y-0.5 overflow-y-auto rounded-lg bg-[var(--surface)] p-2 font-mono text-[10px] text-[var(--ink-secondary)]"
        >
          <div v-for="(entry, idx) in testResult.logs" :key="idx" class="break-all">
            <span class="uppercase opacity-70">[{{ entry.level }}]</span>
            {{ entry.message }}
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
