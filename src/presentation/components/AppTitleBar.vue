<script setup lang="ts">
import { Toggle } from '@/presentation/ui';
import { useI18n } from 'vue-i18n';
import { useRoute, useRouter } from 'vue-router';

import MinusIcon from '~icons/lucide/minus';
import PinIcon from '~icons/lucide/pin';

import AppButton from '@/presentation/components/AppButton.vue';
import { useAppStore } from '@/presentation/stores/app';
import { reportError } from '@/presentation/error-report';
import { notify } from '@/presentation/toast';

const router = useRouter();
const route = useRoute();
const appStore = useAppStore();
const { t } = useI18n();

/** 标题栏导航项：历史与设置，统一遍历渲染 */
const NAV_ITEMS = [
  { path: '/', labelKey: 'titlebar.history' },
  { path: '/settings', labelKey: 'titlebar.settings' },
] as const;

/**
 * 判断导航项是否为当前页面。
 * @param path - 导航目标路径
 * @returns 当前路由与目标一致时返回 true
 */
function isActive(path: string) {
  return route.path === path;
}

/**
 * 按钮显示 "-"；skipTaskbar 下用隐藏到托盘代替系统最小化，退出走托盘菜单。
 * @returns 无返回值（异步完成隐藏或内部兜底提示）
 */
async function hideWindow() {
  try {
    await appStore.hideWindow();
  } catch (e) {
    reportError('titlebar:hide', e);
    notify('toast.operationFailed', 'error');
  }
}

/**
 * 置顶 Toggle 状态由 store 驱动，避免重复调用 IPC。
 * @param next - 目标置顶状态，true 为固定窗口
 * @returns 无返回值（同状态时直接返回）
 */
async function setPinned(next: boolean) {
  if (next === appStore.pinned) return;
  try {
    await appStore.togglePinned();
  } catch (e) {
    reportError('titlebar:pin', e);
    notify('toast.operationFailed', 'error');
  }
}
</script>

<template>
  <!-- 自绘标题栏：空白区由根容器的 deep 拖拽区覆盖，按钮自身保留点击 -->
  <header class="flex h-9 shrink-0 select-none items-center gap-2 bg-transparent px-3">
    <span class="shrink-0 text-sm font-semibold text-content">Raindrops</span>
    <nav class="flex items-center gap-2" :aria-label="t('titlebar.navigation')">
      <AppButton
        v-for="item in NAV_ITEMS"
        :key="item.path"
        appearance="text"
        compact
        :tone="isActive(item.path) ? 'accent' : 'neutral'"
        :class="isActive(item.path) ? 'font-medium' : undefined"
        :aria-current="isActive(item.path) ? 'page' : undefined"
        @pointerdown.stop
        @click="router.push(item.path)"
      >
        {{ t(item.labelKey) }}
      </AppButton>
    </nav>
    <div class="ml-auto flex items-center gap-1.5">
      <Toggle
        :model-value="appStore.pinned"
        :aria-label="t(appStore.pinned ? 'titlebar.unpin' : 'titlebar.pin')"
        as-child
        @pointerdown.stop
        @update:model-value="setPinned"
      >
        <AppButton
          icon-only
          size="md"
          :class="
            appStore.pinned
              ? 'bg-accent! text-canvas! hover:bg-accent!'
              : 'text-content-muted hover:bg-control-hover hover:text-content'
          "
        >
          <PinIcon />
        </AppButton>
      </Toggle>

      <AppButton icon-only size="md" :aria-label="t('titlebar.minimize')" @pointerdown.stop @click="hideWindow">
        <MinusIcon />
      </AppButton>
    </div>
  </header>
</template>
