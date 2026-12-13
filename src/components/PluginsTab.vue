<script setup lang="ts">
import { ref } from 'vue';
import {
  AlertTriangle,
  FolderOpen,
  HelpCircle,
  Plus,
  Puzzle,
  RefreshCw,
  Trash2,
  Upload,
} from 'lucide-vue-next';
import {
  PLUGIN_DOCS_URL,
  inspectPluginPackage,
  installPluginPackage,
  openExternalUrl,
  openPluginsDir,
  reloadPlugins,
  uninstallPlugin,
  type PluginPackageInput,
} from '@/api/tauri';
import { t } from '@/i18n';
import type {
  Locale,
  PluginInspectResult,
  PluginListResponse,
  PluginSummary,
} from '@/types/domain';

const props = defineProps<{
  locale: Locale;
  pluginData: PluginListResponse;
}>();

const emit = defineEmits<{
  updated: [data: PluginListResponse];
  'create-source': [plugin: PluginSummary];
  toast: [message: string, kind?: 'info' | 'error'];
}>();

const zipInputRef = ref<HTMLInputElement | null>(null);
const busy = ref(false);

const pendingInspect = ref<PluginInspectResult | null>(null);
const pendingPackageInput = ref<PluginPackageInput | null>(null);
const uninstallingPlugin = ref<PluginSummary | null>(null);

function pluginDisplayName(p: PluginSummary): string {
  return props.locale === 'en-US' && p.manifest.nameEn ? p.manifest.nameEn : p.manifest.name;
}

function pluginDisplayDesc(p: PluginSummary): string {
  return props.locale === 'en-US' && p.manifest.descriptionEn
    ? p.manifest.descriptionEn
    : p.manifest.description;
}

function triggerZipPicker() {
  zipInputRef.value?.click();
}

async function handleZipSelected(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file) return;

  busy.value = true;
  try {
    const buf = await file.arrayBuffer();
    const pkgInput: PluginPackageInput = { zipBytes: Array.from(new Uint8Array(buf)) };
    const inspected = await inspectPluginPackage(pkgInput);
    pendingInspect.value = inspected;
    pendingPackageInput.value = pkgInput;
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    emit('toast', t('toast.pluginError', { err: msg }), 'error');
  } finally {
    busy.value = false;
  }
}

function cancelInstall() {
  pendingInspect.value = null;
  pendingPackageInput.value = null;
}

async function confirmInstall() {
  if (!pendingPackageInput.value || !pendingInspect.value) return;
  busy.value = true;
  const displayName =
    props.locale === 'en-US' && pendingInspect.value.manifest.nameEn
      ? pendingInspect.value.manifest.nameEn
      : pendingInspect.value.manifest.name;
  try {
    const next = await installPluginPackage(pendingPackageInput.value);
    emit('updated', next);
    emit('toast', t('toast.pluginInstalled', { name: displayName }));
    pendingInspect.value = null;
    pendingPackageInput.value = null;
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    emit('toast', t('toast.pluginError', { err: msg }), 'error');
  } finally {
    busy.value = false;
  }
}

async function handleReload() {
  busy.value = true;
  try {
    const next = await reloadPlugins();
    emit('updated', next);
    emit('toast', t('toast.pluginsReloaded'));
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    emit('toast', t('toast.pluginError', { err: msg }), 'error');
  } finally {
    busy.value = false;
  }
}

async function handleOpenDir() {
  try {
    await openPluginsDir();
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    emit('toast', t('toast.pluginError', { err: msg }), 'error');
  }
}

async function handleOpenDocs() {
  try {
    await openExternalUrl(PLUGIN_DOCS_URL);
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    emit('toast', t('toast.pluginError', { err: msg }), 'error');
  }
}

async function confirmUninstall(deleteSources: boolean) {
  const target = uninstallingPlugin.value;
  if (!target) return;
  busy.value = true;
  try {
    const next = await uninstallPlugin(target.manifest.id, deleteSources);
    emit('updated', next);
    emit('toast', t('toast.pluginUninstalled', { name: pluginDisplayName(target) }));
    uninstallingPlugin.value = null;
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    emit('toast', t('toast.pluginError', { err: msg }), 'error');
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="space-y-3.5">
    <!-- Header Action Bar -->
    <div class="flex flex-wrap items-center justify-between gap-2">
      <span class="flex items-center gap-1 text-[11px] text-[var(--ink-muted)]">
        <span>{{ t('settings.pluginsInstalledCount', { count: pluginData.plugins.length }) }}</span>
        <button
          type="button"
          class="inline-flex h-4 w-4 items-center justify-center rounded-full text-[var(--ink-muted)] transition hover:bg-[var(--recessed)] hover:text-[var(--accent)]"
          :title="t('settings.pluginsDocsTitle')"
          :aria-label="t('settings.pluginsDocsTitle')"
          @click="handleOpenDocs"
        >
          <HelpCircle class="h-3.5 w-3.5" />
        </button>
      </span>

      <div class="flex items-center gap-1.5">
        <input
          ref="zipInputRef"
          type="file"
          accept=".zip"
          class="hidden"
          @change="handleZipSelected"
        />
        <button
          type="button"
          :disabled="busy"
          class="flex items-center gap-1 rounded-xl bg-[var(--accent)] px-2.5 py-1.5 text-[11px] font-medium text-white shadow-xs transition hover:bg-[var(--accent-hover)] disabled:opacity-50"
          @click="triggerZipPicker"
        >
          <Upload class="h-3.5 w-3.5" />
          <span>{{ t('settings.pluginsImportZip') }}</span>
        </button>
        <button
          type="button"
          class="rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)]"
          :title="t('settings.pluginsOpenDir')"
          @click="handleOpenDir"
        >
          <FolderOpen class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          :disabled="busy"
          class="rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1.5 text-[var(--ink-secondary)] transition hover:bg-[var(--recessed)] hover:text-[var(--ink-strong)] disabled:opacity-50"
          :title="t('settings.pluginsReload')"
          @click="handleReload"
        >
          <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': busy }" />
        </button>
      </div>
    </div>

    <!-- Install / Upgrade Permission Confirmation Card -->
    <div
      v-if="pendingInspect"
      class="space-y-2.5 rounded-xl border border-[var(--accent-border)] bg-[var(--surface-subtle)] p-3"
    >
      <div class="flex items-start justify-between gap-2">
        <div>
          <div class="text-xs font-semibold text-[var(--ink-strong)]">
            {{
              pendingInspect.isUpgrade
                ? t('settings.pluginsUpgradeTitle', {
                    from: pendingInspect.existingVersion ?? '?',
                    to: pendingInspect.manifest.version,
                  })
                : t('settings.pluginsInstallTitle')
            }}
          </div>
          <div class="mt-0.5 text-[11px] text-[var(--ink)]">
            {{
              locale === 'en-US' && pendingInspect.manifest.nameEn
                ? pendingInspect.manifest.nameEn
                : pendingInspect.manifest.name
            }}
            <span class="ml-1 font-mono text-[10px] text-[var(--ink-muted)]">
              v{{ pendingInspect.manifest.version }}
            </span>
          </div>
        </div>
      </div>

      <div class="space-y-1">
        <div class="text-[10px] font-medium text-[var(--ink-muted)]">
          {{ t('settings.pluginsNetworkScope') }}
        </div>
        <div class="flex flex-wrap gap-1">
          <span
            v-for="pat in pendingInspect.manifest.permissions.network"
            :key="pat"
            class="rounded-md bg-[var(--surface)] px-2 py-0.5 font-mono text-[10px] text-[var(--ink-secondary)] border border-[var(--border)]"
          >
            {{ pat }}
          </span>
        </div>
        <div
          v-if="pendingInspect.wildcardNetwork"
          class="flex items-center gap-1.5 rounded-lg border border-[#C5503B]/30 bg-[#C5503B]/10 px-2 py-1 text-[11px] text-[#C5503B]"
        >
          <AlertTriangle class="h-3.5 w-3.5 shrink-0" />
          <span>{{ t('settings.pluginsWildcardWarn') }}</span>
        </div>
      </div>

      <div class="flex justify-end gap-2">
        <button
          type="button"
          class="rounded-lg px-2.5 py-1 text-[11px] text-[var(--ink-muted)] hover:bg-[var(--recessed)]"
          @click="cancelInstall"
        >
          {{ t('editor.cancel') }}
        </button>
        <button
          type="button"
          :disabled="busy"
          class="rounded-lg bg-[var(--accent)] px-3 py-1 text-[11px] font-medium text-white hover:bg-[var(--accent-hover)] disabled:opacity-50"
          @click="confirmInstall"
        >
          {{
            pendingInspect.isUpgrade
              ? t('settings.pluginsConfirmUpgrade')
              : t('settings.pluginsConfirmInstall')
          }}
        </button>
      </div>
    </div>

    <!-- Uninstall Confirmation Banner -->
    <div
      v-if="uninstallingPlugin"
      class="space-y-2 rounded-xl border border-[#C5503B]/35 bg-[#C5503B]/10 p-3 text-[11px]"
    >
      <div class="font-semibold text-[#C5503B]">
        {{ t('settings.pluginsUninstallConfirmTitle', { name: pluginDisplayName(uninstallingPlugin) }) }}
      </div>
      <p v-if="uninstallingPlugin.sourceCount > 0" class="text-[var(--ink)]">
        {{ t('settings.pluginsUninstallHasSources', { count: uninstallingPlugin.sourceCount }) }}
      </p>
      <div class="flex flex-wrap justify-end gap-1.5">
        <button
          type="button"
          class="rounded-lg px-2.5 py-1 text-[var(--ink-secondary)] hover:bg-[var(--surface)]"
          @click="uninstallingPlugin = null"
        >
          {{ t('editor.cancel') }}
        </button>
        <button
          type="button"
          :disabled="busy"
          class="rounded-lg border border-[#C5503B]/40 bg-[var(--surface)] px-2.5 py-1 font-medium text-[#C5503B] hover:bg-[#C5503B]/10"
          @click="confirmUninstall(false)"
        >
          {{ t('settings.pluginsUninstallKeepSources') }}
        </button>
        <button
          v-if="uninstallingPlugin.sourceCount > 0"
          type="button"
          :disabled="busy"
          class="rounded-lg bg-[#C5503B] px-2.5 py-1 font-medium text-white hover:opacity-90"
          @click="confirmUninstall(true)"
        >
          {{ t('settings.pluginsUninstallDeleteSources') }}
        </button>
      </div>
    </div>

    <!-- Broken Plugin Load Errors -->
    <div
      v-if="pluginData.errors.length > 0"
      class="space-y-1 rounded-xl border border-[#C5503B]/30 bg-[#C5503B]/10 p-2.5 text-[11px] text-[#C5503B]"
    >
      <div class="font-medium">
        {{ t('settings.pluginsLoadErrors', { count: pluginData.errors.length }) }}
      </div>
      <div v-for="err in pluginData.errors" :key="err.dirName" class="font-mono text-[10px]">
        {{ err.dirName }}: {{ err.error }}
      </div>
    </div>

    <!-- Installed Plugins List -->
    <div v-if="pluginData.plugins.length > 0" class="space-y-2">
      <div
        v-for="plugin in pluginData.plugins"
        :key="plugin.manifest.id"
        class="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-3"
      >
        <div class="flex items-start justify-between gap-2">
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-1.5">
              <Puzzle class="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
              <span class="truncate text-xs font-semibold text-[var(--ink-strong)]">
                {{ pluginDisplayName(plugin) }}
              </span>
              <span class="rounded bg-[var(--recessed)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--ink-muted)]">
                v{{ plugin.manifest.version }}
              </span>
              <span class="rounded bg-[var(--surface)] px-1.5 py-0.5 text-[10px] text-[var(--ink-secondary)]">
                {{ t('settings.pluginsSourceCount', { count: plugin.sourceCount }) }}
              </span>
            </div>
            <p
              v-if="pluginDisplayDesc(plugin)"
              class="mt-1 text-[11px] leading-relaxed text-[var(--ink-secondary)]"
            >
              {{ pluginDisplayDesc(plugin) }}
            </p>
            <div class="mt-1.5 flex flex-wrap gap-1">
              <span
                v-for="pat in plugin.manifest.permissions.network"
                :key="pat"
                class="rounded bg-[var(--surface)] px-1.5 py-0.5 font-mono text-[9.5px] text-[var(--ink-muted)]"
              >
                {{ pat }}
              </span>
            </div>
          </div>

          <div class="flex shrink-0 items-center gap-1">
            <button
              type="button"
              class="flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-[11px] font-medium text-white transition hover:bg-[var(--accent-hover)]"
              @click="emit('create-source', plugin)"
            >
              <Plus class="h-3 w-3" />
              <span>{{ t('settings.pluginsCreateSource') }}</span>
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-[#C5503B]/10 hover:text-[#C5503B]"
              :title="t('settings.pluginsUninstall')"
              @click="uninstallingPlugin = plugin"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Empty State -->
    <div
      v-else
      class="rounded-xl border border-dashed border-[var(--border)] bg-[var(--surface-subtle)] px-4 py-8 text-center text-[11px] leading-relaxed text-[var(--ink-muted)]"
    >
      {{ t('settings.pluginsEmpty') }}
    </div>
  </div>
</template>
