<script setup lang="ts">
import { CollapsibleContent, CollapsibleRoot, Link } from '@/presentation/ui';
import { computed, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';

import DownloadIcon from '~icons/lucide/download';
import ExternalLinkIcon from '~icons/lucide/external-link';
import GitBranchIcon from '~icons/lucide/git-branch';
import GithubIcon from '~icons/lucide/github';
import RefreshCwIcon from '~icons/lucide/refresh-cw';
import RotateCcwIcon from '~icons/lucide/rotate-ccw';
import TrashIcon from '~icons/lucide/trash-2';
import UploadIcon from '~icons/lucide/upload';

import { backupUseCases, systemUseCases } from '@/composition/bootstrap';
import {
  CONTENT_MAX_LINES_RANGE,
  CORNER_RADIUS_RANGE,
  DEFAULT_SETTINGS,
  FONT_SIZE_RANGE,
  LIST_GAP_RANGE,
  LIST_PADDING_RANGE,
  MAX_ITEMS_LIMIT,
  isAccentColor,
  isLanguage,
  isColorStyle,
  isWindowSizeMode,
} from '@/domain/entity/settings';
import AppButton from '@/presentation/components/AppButton.vue';
import AppDialog from '@/presentation/components/AppDialog.vue';
import AppDivider from '@/presentation/components/AppDivider.vue';
import AppScrollArea from '@/presentation/components/AppScrollArea.vue';
import SettingNumberField from '@/presentation/components/SettingNumberField.vue';
import SettingShortcut from '@/presentation/components/SettingShortcut.vue';
import SettingSlider from '@/presentation/components/SettingSlider.vue';
import { useDialogScrollRestore } from '@/presentation/composables/useDialogScrollRestore';
import { useProjectLinks } from '@/presentation/composables/useProjectLinks';
import { useUpdateCheck } from '@/presentation/composables/useUpdateCheck';
import { useShortcutCapture } from '@/presentation/composables/useShortcutCapture';
import { useSystemFonts } from '@/presentation/composables/useSystemFonts';
import SettingRow from '@/presentation/components/SettingRow.vue';
import SettingSwitch from '@/presentation/components/SettingSwitch.vue';
import SettingColor from '@/presentation/components/SettingColor.vue';
import SettingSelect from '@/presentation/components/SettingSelect.vue';
import { LANGUAGE_OPTIONS } from '@/presentation/i18n';
import { useAppStore } from '@/presentation/stores/app';
import { useHistoryStore } from '@/presentation/stores/history';
import { useSettingsStore } from '@/presentation/stores/settings';
import { ACCENT_OPTIONS, WINDOW_SIZE_OPTIONS } from '@/presentation/settings/options';
import { COLOR_STYLE_LIST } from '@/presentation/theme/color-styles';
import { LAYOUTS } from '@/presentation/theme/layouts';
import { notify } from '@/presentation/toast';
import { reportError } from '@/presentation/error-report';
import { logDebug } from '@/presentation/logger';

const { t } = useI18n();
const { openGitHub, openGitee } = useProjectLinks();
const { currentVersion, checkingUpdate, updating, updateProgress, checkForUpdates } = useUpdateCheck();
const buildType = import.meta.env.PROD ? 'release' : 'dev';
const settings = useSettingsStore();
const history = useHistoryStore();
const appStore = useAppStore();
/**
 * 当前平台是否支持窗口特效；能力未知时按支持处理。
 * @returns 平台能力标记，缺省 true
 */
const supportsWindowEffects = computed(() => appStore.platform?.windowEffectsSupported ?? true);
/**
 * 当前平台是否支持在光标位置显示窗口；能力未知时按支持处理。
 * @returns 平台能力标记，缺省 true
 */
const supportsCursorPosition = computed(() => appStore.platform?.cursorPositionSupported ?? true);

/**
 * 配色风格下拉选项，文案取自 i18n。
 * @returns 带 value/label 的配色选项数组
 */
const colorStyleOptions = computed(() =>
  COLOR_STYLE_LIST.map(style => ({ value: style.id, label: t(style.labelKey) }))
);
/**
 * 语言下拉选项，文案取自 i18n。
 * @returns 带 value/label 的语言选项数组
 */
const languageOptions = computed(() =>
  LANGUAGE_OPTIONS.map(option => ({ value: option.value, label: t(option.labelKey) }))
);
/**
 * 强调色下拉选项，文案取自 i18n。
 * @returns 带 value/label 的强调色选项数组
 */
const accentOptions = computed(() =>
  ACCENT_OPTIONS.map(option => ({ value: option.value, label: t(option.labelKey) }))
);
/**
 * 排版预设下拉选项，文案取自 i18n。
 * @returns 带 value/label 的排版选项数组
 */
const layoutOptions = computed(() => LAYOUTS.map(layout => ({ value: layout.id, label: t(layout.labelKey) })));
/**
 * 窗口尺寸下拉选项，文案取自 i18n。
 * @returns 带 value/label 的窗口尺寸选项数组
 */
const windowSizeOptions = computed(() =>
  WINDOW_SIZE_OPTIONS.map(option => ({ value: option.value, label: t(option.labelKey) }))
);
const maxItemsInput = ref(10000);
const showClearConfirm = ref(false);
const showResetConfirm = ref(false);
const showLayoutDialog = ref(false);
/** Win+V 让位/恢复进行中（含资源管理器重启） */
const winVToggling = ref(false);
/** 提权自启安装/卸载进行中（可能等待 UAC） */
const elevatedAutostartToggling = ref(false);
const scrollAreaRef = ref<{ viewport: HTMLElement } | null>(null);
const clearTriggerRef = ref<InstanceType<typeof AppButton> | null>(null);
const { rememberScroll, onCloseAutoFocus } = useDialogScrollRestore(scrollAreaRef, clearTriggerRef);
const { fontFamilyOptions, loadSystemFonts } = useSystemFonts();
const { capturingShortcut, capturedDisplay, startShortcutCapture } = useShortcutCapture(shortcut =>
  settings.setToggleShortcut(shortcut)
);

/** 系统能力：仅 Windows 提供真实操作，其他平台由 Rust 空实现降级 */
const isWindows = computed(() => appStore.platform?.os === 'windows');

/**
 * 让位/恢复 Win+V：改动注册表并重启资源管理器，失败时回读真实状态纠正开关。
 * @param enable - true 让位给本应用
 * @returns 无返回值（异步完成）
 */
async function onWinVChange(enable: boolean) {
  if (winVToggling.value) return;
  winVToggling.value = true;
  try {
    await appStore.setWinVOptimized(enable);
  } catch (e) {
    reportError('settings:winV', e);
    try {
      appStore.isWinVOptimized = await systemUseCases.isWinVOptimized();
    } catch {
      appStore.isWinVOptimized = false;
    }
    notify('settings.winVFailed', 'error');
  } finally {
    winVToggling.value = false;
  }
}

/**
 * 开关提权自启：非管理员时会弹一次 UAC；取消失败时回读真实状态。
 * @param enable - true 安装最高权限登录任务
 * @returns 无返回值（异步完成）
 */
async function onElevatedAutostartChange(enable: boolean) {
  if (elevatedAutostartToggling.value) return;
  elevatedAutostartToggling.value = true;
  try {
    await appStore.setElevatedAutostart(enable);
    // 提权任务承担开机启动，同步普通自启标记让 UI 与实际行为一致
    if (enable && !settings.autoStart) await settings.setAutoStart(true);
    notify(enable ? 'settings.elevatedAutostartOn' : 'settings.elevatedAutostartOff', 'success');
  } catch (e) {
    reportError('settings:elevatedAutostart', e);
    try {
      appStore.isElevatedAutostart = await systemUseCases.isElevatedAutostartEnabled();
    } catch {
      appStore.isElevatedAutostart = false;
    }
    notify('settings.elevationCancelled', 'error');
  } finally {
    elevatedAutostartToggling.value = false;
  }
}

/**
 * 普通开机自启开关：关闭时连带卸掉提权任务，避免任务仍在后台拉起应用。
 * @param enable - true 开启普通自启
 * @returns 无返回值（异步完成）
 */
async function onAutoStartChange(enable: boolean) {
  await settings.setAutoStart(enable);
  if (enable || !appStore.isElevatedAutostart) return;
  try {
    await appStore.setElevatedAutostart(false);
  } catch (e) {
    reportError('settings:autoStart', e);
  }
}

/**
 * 以管理员身份重启：成功后进程退出，无需更新本地状态。
 * @returns 无返回值（异步完成；UAC 取消时提示并保持运行）
 */
async function onRestartAsAdmin() {
  try {
    await appStore.restartAsAdmin();
  } catch (e) {
    reportError('settings:restartAsAdmin', e);
  }
}

/**
 * 打开清空确认框，先保存当前滚动位置。
 * @returns 无返回值
 */
function openClearConfirm() {
  rememberScroll();
  showClearConfirm.value = true;
}

watch(
  () => settings.maxItems,
  value => {
    maxItemsInput.value = value;
  }
);

onMounted(async () => {
  if (!settings.loaded)
    try {
      await settings.load();
    } catch (e) {
      reportError('settings:load', e);
      notify('toast.loadFailed', 'error');
    }

  void loadSystemFonts();
  maxItemsInput.value = settings.maxItems;
});

/**
 * 提交最大条数：校验为正整数后持久化，失败则回退输入框。
 * @param value - 输入框可选的值，缺省时取 maxItemsInput
 * @returns 无返回值（异步完成持久化）
 */
async function commitMaxItems(value?: number) {
  const next = Number(value ?? maxItemsInput.value);
  if (Number.isFinite(next) && next > 0) {
    const ok = await settings.setMaxItems(Math.floor(next));
    if (ok) history.markDirty();
    else maxItemsInput.value = settings.maxItems;
  } else maxItemsInput.value = settings.maxItems;
}

/**
 * 导出备份文件，成功/失败均给出提示。
 * @returns 无返回值（异步完成导出）
 */
async function onExport() {
  try {
    if (await backupUseCases.export()) {
      logDebug('backup:exported');
      notify('settings.exported');
    }
  } catch (e) {
    reportError('backup:export', e);
    notify('settings.exportFailed', 'error');
  }
}

/**
 * 导入备份文件；有新条目时重新加载历史列表并提示导入结果。
 * @returns 无返回值（用户取消或异步完成导入）
 */
async function onImport() {
  try {
    const added = await backupUseCases.import();
    if (added === null) return;
    logDebug('backup:imported', { added });
    if (added > 0) await history.load();
    notify(added > 0 ? 'settings.imported' : 'settings.importNoNew', 'info');
  } catch (e) {
    reportError('backup:import', e);
    notify('settings.importFailed', 'error');
  }
}

/**
 * 主题下拉变更：清空选择时忽略，保持当前主题。
 * @param value - 下拉框发出的值，需通过主题类型守卫
 * @returns 无返回值
 */
function onColorStyleChange(value: unknown) {
  // Select 清空选择时会 emit undefined；忽略它，保持当前配色不消失
  if (!isColorStyle(value)) return;
  void settings.setColorStyle(value);
}

/**
 * 排版预设下拉变更：默认布局直接应用预设，自定义则打开弹窗让用户调整。
 * @param value - 下拉框发出的排版预设 id
 * @returns 无返回值
 */
async function onLayoutChange(value: unknown) {
  if (typeof value !== 'string') return;
  const ok = await settings.setLayout(value);
  if (!ok) return;
  if (value === 'custom') showLayoutDialog.value = true;
}

/**
 * 强调色下拉变更；非法值直接忽略。
 * @param value - 下拉框发出的值，需通过强调色类型守卫
 * @returns 无返回值
 */
function onAccentChange(value: unknown) {
  if (!isAccentColor(value)) return;
  void settings.setAccentColor(value);
}

/**
 * 自定义强调色变更；非法值由颜色控件与 store 双重拦截。
 * @param value - 颜色控件发出的规范化颜色
 * @returns 无返回值
 */
function onAccentCustomChange(value: string) {
  void settings.setAccentCustomColor(value);
}

/**
 * 字体下拉变更；空值或非字符串直接忽略。
 * @param value - 下拉框发出的字体名称
 * @returns 无返回值
 */
function onFontFamilyChange(value: unknown) {
  if (typeof value !== 'string' || !value) return;
  void settings.setFontFamily(value);
}

/**
 * 语言下拉变更；非法值直接忽略。
 * @param value - 下拉框发出的值，需通过语言类型守卫
 * @returns 无返回值
 */
function onLanguageChange(value: unknown) {
  if (!isLanguage(value)) return;
  void settings.setLanguage(value);
}

/**
 * 窗口尺寸下拉变更；非法值直接忽略。
 * @param value - 下拉框发出的值，需通过尺寸类型守卫
 * @returns 无返回值
 */
function onWindowSizeChange(value: unknown) {
  if (!isWindowSizeMode(value)) return;
  void settings.setWindowSize(value);
}

/**
 * 确认清空历史；失败时保留确认框，错误由 store 统一提示。
 * @returns 无返回值（异步完成清空）
 */
async function confirmClear() {
  // 失败时保留确认框，错误由 store 统一提示
  if (await history.clear()) showClearConfirm.value = false;
}

/**
 * 确认恢复默认设置，并按结果提示成功或失败。
 * @returns 无返回值（异步完成重置）
 */
async function confirmReset() {
  const ok = await settings.resetToDefaults();
  if (ok) history.markDirty();
  notify(ok ? 'settings.resetDone' : 'settings.resetFailed', ok ? 'success' : 'error');
  showResetConfirm.value = false;
}
</script>

<template>
  <div class="min-h-0 flex-1">
    <h1 class="sr-only">{{ t('settings.title') }}</h1>
    <AppScrollArea ref="scrollAreaRef" height="h-full" padding="h-full w-full p-3">
      <!-- 外观 -->
      <section class="mb-5">
        <h2 class="mb-2 text-xs font-medium uppercase tracking-wide text-content">{{ t('settings.appearance') }}</h2>
        <div class="flex flex-col" :style="{ rowGap: 'var(--list-gap)' }">
          <SettingRow :label="t('settings.colorStyleLabel')">
            <SettingSelect
              :model-value="settings.colorStyle"
              :options="colorStyleOptions"
              @update:model-value="onColorStyleChange"
            />
          </SettingRow>
          <div>
            <SettingRow :label="t('settings.accentColor')">
              <SettingSelect
                :model-value="settings.accentColor"
                :options="accentOptions"
                min-width="6rem"
                @update:model-value="onAccentChange"
              />
            </SettingRow>
            <!-- 自定义颜色：Collapsible 管理开合状态，grid 行高过渡由 CSS 接管 -->
            <CollapsibleRoot :open="settings.accentColor === 'custom'" :unmount-on-hide="false" class="setting-reveal">
              <CollapsibleContent force-mount :inert="settings.accentColor !== 'custom'">
                <div class="pt-2">
                  <SettingRow :label="t('settings.accentCustomColor')">
                    <SettingColor
                      :model-value="settings.accentCustomColor"
                      @update:model-value="onAccentCustomChange"
                    />
                  </SettingRow>
                </div>
              </CollapsibleContent>
            </CollapsibleRoot>
          </div>
          <SettingRow :label="t('settings.layoutLabel')">
            <SettingSelect
              :model-value="settings.layout"
              :options="layoutOptions"
              min-width="7rem"
              @update:model-value="onLayoutChange"
            />
          </SettingRow>
          <SettingRow :label="t('settings.languageLabel')">
            <SettingSelect
              :model-value="settings.language"
              :options="languageOptions"
              min-width="7rem"
              @update:model-value="onLanguageChange"
            />
          </SettingRow>
          <SettingRow :label="t('settings.backgroundBlur')">
            <SettingSwitch
              :model-value="settings.backgroundBlur"
              :disabled="!supportsWindowEffects"
              :title="supportsWindowEffects ? undefined : t('settings.platformUnsupported')"
              @update:model-value="settings.setBackgroundBlur"
            />
          </SettingRow>
        </div>
      </section>

      <!-- 窗口 -->
      <section class="mb-5">
        <h2 class="mb-2 text-xs font-medium uppercase tracking-wide text-content">{{ t('settings.window') }}</h2>
        <div class="flex flex-col" :style="{ rowGap: 'var(--list-gap)' }">
          <SettingRow :label="t('settings.windowSize')">
            <SettingSelect
              :model-value="settings.windowSize"
              :options="windowSizeOptions"
              min-width="6rem"
              @update:model-value="onWindowSizeChange"
            />
          </SettingRow>
          <SettingRow :label="t('settings.showAtCursor')">
            <SettingSwitch
              :model-value="settings.showAtCursor"
              :disabled="!supportsCursorPosition"
              :title="supportsCursorPosition ? undefined : t('settings.platformUnsupported')"
              @update:model-value="settings.setShowAtCursor"
            />
          </SettingRow>
        </div>
      </section>

      <!-- 列表 -->
      <section class="mb-5">
        <h2 class="mb-2 text-xs font-medium uppercase tracking-wide text-content">{{ t('settings.list') }}</h2>
        <div class="flex flex-col" :style="{ rowGap: 'var(--list-gap)' }">
          <SettingRow :label="t('settings.showSearchBar')">
            <SettingSwitch :model-value="settings.showSearchBar" @update:model-value="settings.setShowSearchBar" />
          </SettingRow>
          <SettingRow :label="t('settings.showBottomBar')">
            <SettingSwitch :model-value="settings.showBottomBar" @update:model-value="settings.setShowBottomBar" />
          </SettingRow>
          <SettingRow :label="t('settings.showHoverPreview')">
            <SettingSwitch
              :model-value="settings.showHoverPreview"
              @update:model-value="settings.setShowHoverPreview"
            />
          </SettingRow>
          <SettingRow :label="t('settings.moveToFrontOnPaste')">
            <SettingSwitch
              :model-value="settings.moveToFrontOnPaste"
              @update:model-value="settings.setMoveToFrontOnPaste"
            />
          </SettingRow>
        </div>
      </section>

      <!-- 系统 -->
      <section class="mb-5">
        <h2 class="mb-2 text-xs font-medium uppercase tracking-wide text-content">{{ t('settings.system') }}</h2>
        <div class="flex flex-col" :style="{ rowGap: 'var(--list-gap)' }">
          <div>
            <SettingRow :label="t('settings.autoStart')">
              <SettingSwitch :model-value="settings.autoStart" @update:model-value="onAutoStartChange" />
            </SettingRow>
            <!-- 提权自启是开机自启的子选项：开启后才展开，复用折叠动画 -->
            <CollapsibleRoot
              v-if="isWindows"
              :open="settings.autoStart"
              :unmount-on-hide="false"
              class="setting-reveal"
            >
              <CollapsibleContent force-mount :inert="!settings.autoStart">
                <div :style="{ paddingTop: 'var(--list-gap)' }">
                  <SettingRow :label="t('settings.elevatedAutostart')">
                    <SettingSwitch
                      :model-value="appStore.isElevatedAutostart"
                      :loading="elevatedAutostartToggling"
                      :title="t('settings.elevatedAutostartHint')"
                      @update:model-value="onElevatedAutostartChange"
                    />
                  </SettingRow>
                </div>
              </CollapsibleContent>
            </CollapsibleRoot>
          </div>
          <div>
            <SettingRow :label="t('settings.hideTrayIcon')">
              <SettingSwitch :model-value="settings.hideTrayIcon" @update:model-value="settings.setHideTrayIcon" />
            </SettingRow>
            <!-- Win+V 让位时快捷键由 Win+V 接管：收进同组，折叠后不再额外占用行间距 -->
            <CollapsibleRoot :open="!appStore.isWinVOptimized" :unmount-on-hide="false" class="setting-reveal">
              <CollapsibleContent force-mount :inert="appStore.isWinVOptimized">
                <div :style="{ paddingTop: 'var(--list-gap)' }">
                  <SettingRow :label="t('settings.shortcut')">
                    <SettingShortcut
                      :display-text="
                        capturingShortcut ? capturedDisplay || t('settings.shortcutCapturing') : settings.toggleShortcut
                      "
                      @click="startShortcutCapture"
                    />
                  </SettingRow>
                </div>
              </CollapsibleContent>
            </CollapsibleRoot>
          </div>
          <template v-if="isWindows">
            <SettingRow :label="t('settings.winVOptimize')">
              <SettingSwitch
                :model-value="appStore.isWinVOptimized"
                :loading="winVToggling"
                :title="t('settings.winVOptimizeHint')"
                @update:model-value="onWinVChange"
              />
            </SettingRow>
            <SettingRow :label="t('settings.restartAsAdmin')" :disabled="appStore.isElevated">
              <AppButton appearance="soft" :disabled="appStore.isElevated" @click="onRestartAsAdmin">
                {{ t('settings.restart') }}
              </AppButton>
            </SettingRow>
          </template>
        </div>
      </section>

      <!-- 历史 -->
      <section>
        <h2 class="mb-2 text-xs font-medium uppercase tracking-wide text-content">{{ t('settings.history') }}</h2>
        <div class="flex flex-col" :style="{ rowGap: 'var(--list-gap)' }">
          <SettingRow :label="t('settings.maxItems')">
            <SettingNumberField
              :model-value="maxItemsInput"
              :min="1"
              :max="MAX_ITEMS_LIMIT"
              @update:model-value="commitMaxItems"
            />
          </SettingRow>
          <SettingRow :label="t('settings.export')">
            <AppButton appearance="solid" tone="neutral" :aria-label="t('settings.export')" @click="onExport">
              <DownloadIcon />
              {{ t('settings.exportAction') }}
            </AppButton>
          </SettingRow>
          <SettingRow :label="t('settings.import')">
            <AppButton appearance="solid" tone="neutral" :aria-label="t('settings.import')" @click="onImport">
              <UploadIcon />
              {{ t('settings.importAction') }}
            </AppButton>
          </SettingRow>
          <div class="flex gap-2">
            <AppButton appearance="solid" tone="neutral" size="md" class="flex-1" @click="showResetConfirm = true">
              <RotateCcwIcon />
              {{ t('settings.resetAction') }}
            </AppButton>
            <AppButton
              ref="clearTriggerRef"
              appearance="solid"
              tone="neutral"
              size="md"
              class="flex-1"
              @click="openClearConfirm"
            >
              <TrashIcon />
              {{ t('settings.clear') }}
            </AppButton>
          </div>
        </div>
      </section>

      <footer class="mt-3 flex flex-col items-center gap-1">
        <div class="flex items-center gap-2 leading-4">
          <span class="inline-flex items-center text-xs text-content-muted"
            >v{{ currentVersion }} - {{ buildType }}</span
          >
          <Link
            as="button"
            type="button"
            :disabled="checkingUpdate || updating"
            class="inline-flex items-center gap-1 leading-4 disabled:cursor-wait disabled:opacity-60"
            @click="checkForUpdates"
          >
            <RefreshCwIcon class="h-3 w-3" :class="checkingUpdate || updating ? 'animate-spin' : ''" />
            {{
              updating
                ? updateProgress > 0
                  ? t('settings.updatingPercent', { percent: updateProgress })
                  : t('settings.updating')
                : t('settings.checkUpdate')
            }}
          </Link>
        </div>
        <div class="flex items-center gap-3">
          <Link as="button" type="button" class="inline-flex items-center gap-1" @click="openGitHub">
            <GithubIcon class="h-3 w-3" />
            GitHub
            <ExternalLinkIcon class="h-3 w-3" />
          </Link>
          <AppDivider orientation="vertical" :length="12" />
          <Link as="button" type="button" class="inline-flex items-center gap-1" @click="openGitee">
            <GitBranchIcon class="h-3 w-3" />
            Gitee
            <ExternalLinkIcon class="h-3 w-3" />
          </Link>
        </div>
      </footer>
    </AppScrollArea>

    <!-- 清空确认 -->
    <AppDialog
      v-model:open="showClearConfirm"
      :title="t('settings.clearTitle')"
      :description="t('settings.clearDescription')"
      @close-auto-focus="onCloseAutoFocus"
    >
      <template #footer>
        <AppButton appearance="soft" tone="neutral" @click="showClearConfirm = false">{{
          t('settings.cancel')
        }}</AppButton>
        <AppButton appearance="solid" tone="danger" @click="confirmClear">{{ t('settings.confirmClear') }}</AppButton>
      </template>
    </AppDialog>

    <!-- 重置确认 -->
    <AppDialog
      v-model:open="showResetConfirm"
      :title="t('settings.resetTitle')"
      :description="t('settings.resetDescription')"
    >
      <template #footer>
        <AppButton appearance="soft" tone="neutral" @click="showResetConfirm = false">{{
          t('settings.cancel')
        }}</AppButton>
        <AppButton appearance="solid" tone="danger" @click="confirmReset">{{ t('settings.confirmReset') }}</AppButton>
      </template>
    </AppDialog>

    <!-- 自定义排版弹窗：集中放置字号/间距/字体/紧凑/行数 -->
    <AppDialog v-model:open="showLayoutDialog" :title="t('settings.layoutDialogTitle')">
      <div class="space-y-2">
        <SettingRow :label="t('settings.fontFamily')" dense>
          <SettingSelect
            :model-value="settings.fontFamily"
            :options="fontFamilyOptions"
            min-width="7rem"
            @update:model-value="onFontFamilyChange"
          />
        </SettingRow>
        <SettingRow :label="t('settings.fontSize')" dense>
          <SettingSlider
            :model-value="settings.fontSize"
            :min="FONT_SIZE_RANGE.min"
            :max="FONT_SIZE_RANGE.max"
            :default-value="DEFAULT_SETTINGS.fontSize"
            :persist="value => settings.setFontSize(value)"
            @update:model-value="settings.fontSize = $event"
          />
        </SettingRow>
        <SettingRow :label="t('settings.cornerRadius')" dense>
          <SettingSlider
            :model-value="settings.cornerRadius"
            :min="CORNER_RADIUS_RANGE.min"
            :max="CORNER_RADIUS_RANGE.max"
            :default-value="DEFAULT_SETTINGS.cornerRadius"
            :persist="value => settings.setCornerRadius(value)"
            @update:model-value="settings.cornerRadius = $event"
          />
        </SettingRow>
        <SettingRow :label="t('settings.listGap')" dense>
          <SettingSlider
            :model-value="settings.listGap"
            :min="LIST_GAP_RANGE.min"
            :max="LIST_GAP_RANGE.max"
            :default-value="DEFAULT_SETTINGS.listGap"
            :persist="value => settings.setListGap(value)"
            @update:model-value="settings.listGap = $event"
          />
        </SettingRow>
        <SettingRow :label="t('settings.listPadding')" dense>
          <SettingSlider
            :model-value="settings.listPadding"
            :min="LIST_PADDING_RANGE.min"
            :max="LIST_PADDING_RANGE.max"
            :default-value="DEFAULT_SETTINGS.listPadding"
            :persist="value => settings.setListPadding(value)"
            @update:model-value="settings.listPadding = $event"
          />
        </SettingRow>
        <SettingRow :label="t('settings.compactList')" dense>
          <SettingSwitch :model-value="settings.compactList" @update:model-value="settings.setCompactList" />
        </SettingRow>
        <SettingRow :label="t('settings.contentMaxLines')" dense>
          <SettingSlider
            :model-value="settings.contentMaxLines"
            :min="CONTENT_MAX_LINES_RANGE.min"
            :max="CONTENT_MAX_LINES_RANGE.max"
            :default-value="DEFAULT_SETTINGS.contentMaxLines"
            :persist="value => settings.setContentMaxLines(value)"
            @update:model-value="settings.contentMaxLines = $event"
          />
        </SettingRow>
      </div>
      <template #footer>
        <AppButton appearance="soft" tone="neutral" @click="showLayoutDialog = false">
          {{ t('settings.layoutDialogDone') }}
        </AppButton>
      </template>
    </AppDialog>
  </div>
</template>
