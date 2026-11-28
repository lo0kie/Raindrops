<script setup lang="ts">
import { ToastProvider } from '@/presentation/ui';
import { useEventListener } from '@vueuse/core';
import { nextTick, onMounted, onUnmounted, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRoute, useRouter } from 'vue-router';

import { appEvents, windowUseCases } from '@/composition/bootstrap';
import AppTitleBar from '@/presentation/components/AppTitleBar.vue';
import AppToasts from '@/presentation/components/AppToasts.vue';
import { useScrollHoverRefresh } from '@/presentation/composables/useScrollHoverRefresh';
import { useWindowDragCursor } from '@/presentation/composables/useWindowDragCursor';
import { closeHoverPreview } from '@/presentation/composables/useHoverPreview';
import { reportError } from '@/presentation/error-report';
import { useAppStore } from '@/presentation/stores/app';
import { useSettingsStore } from '@/presentation/stores/settings';
import { flushExpiredToasts, notify, toastManager } from '@/presentation/toast';
import { logDebug } from '@/presentation/logger';

const router = useRouter();
const route = useRoute();
const { t } = useI18n();
const appStore = useAppStore();
const settingsStore = useSettingsStore();
const scrollHover = useScrollHoverRefresh();
useWindowDragCursor();

// 焦点样式只在键盘 Tab 导航时出现：指针按下即移除标记，避免鼠标点击也画出焦点框
useEventListener(window, 'keydown', event => {
  if (event.key === 'Tab') document.documentElement.classList.add('keyboard-focus');
});
useEventListener(
  window,
  'pointerdown',
  () => {
    document.documentElement.classList.remove('keyboard-focus');
  },
  { capture: true }
);

/**
 * 全局 Escape：没有弹层或控件先处理时隐藏窗口。
 * 对话框、菜单、下拉和快捷键捕获会先消费 Escape 并 preventDefault，这里只处理剩余情况。
 * @param event - 全局 keydown 事件
 * @returns 无返回值（异步执行隐藏）
 */
function onGlobalEscape(event: KeyboardEvent) {
  if (event.key !== 'Escape' || event.defaultPrevented || event.repeat) return;
  if (event.ctrlKey || event.shiftKey || event.altKey || event.metaKey) return;
  // 中文输入法取消候选词也会发出 Escape，不能把窗口一起隐藏
  if (event.isComposing) return;
  if (
    document.querySelector(
      '[role="dialog"][data-state="open"], [role="alertdialog"][data-state="open"], [role="menu"][data-state="open"], [role="listbox"][data-state="open"]'
    )
  )
    return;
  void appStore.hideWindow().catch(e => reportError('app:escapeHide', e));
}

useEventListener(window, 'keydown', onGlobalEscape);

/** 窗口显示前忽略 DOM blur，避免隐藏阶段误加 inactive 样式 */
let windowReady = false;

// 路由切换后把焦点交给主内容，屏幕阅读器会从新页面标题重新开始
watch(
  () => route.fullPath,
  async () => {
    scrollHover.cancel();
    closeHoverPreview();
    await nextTick();
    document.getElementById('main-content')?.focus();
  }
);
let unlistenSettings: (() => void) | undefined;
let unlistenAutoStart: (() => void) | undefined;

/**
 * 窗口失焦时切到实色材质；钉住状态下保持显示，不自动隐藏。
 * @returns void（异步完成隐藏动作）
 */
async function handleBlur() {
  if (!windowReady) return;
  logDebug('app:blur', { pinned: appStore.pinned });
  document.documentElement.classList.add('window-inactive');
  if (appStore.pinned) return;
  try {
    await appStore.hideWindow();
  } catch (e) {
    reportError('app:hideWindow', e);
  }
}

/**
 * 中键按下只吞掉事件，避免触发浏览器中键滚动或打开链接。
 * @param event - 指针事件，仅 button 为 1（中键）时处理
 * @returns void
 */
function onMiddleDown(event: PointerEvent) {
  if (event.button !== 1) return;
  event.preventDefault();
}

/**
 * 屏蔽中键的 auxclick 默认行为，与 onMiddleDown 双保险防止误触发。
 * @param event - 鼠标事件，仅 button 为 1（中键）时处理
 * @returns void
 */
function onAuxClick(event: MouseEvent) {
  if (event.button !== 1) return;
  event.preventDefault();
}

/**
 * 窗口重新聚焦后恢复模糊材质（移除失焦时加的实色标记）。
 * @returns void
 */
function handleFocus() {
  document.documentElement.classList.remove('window-inactive');
  // 失焦期间 WebView 冻结了 setTimeout，toast 的关闭计时被暂停；
  // 重新聚焦时按绝对到期时间清理，避免消息卡在界面上直到用户交互才继续倒数。
  flushExpiredToasts();
}

useEventListener(window, 'blur', handleBlur);
useEventListener(window, 'focus', handleFocus);

onMounted(async () => {
  // 启动时应用持久化的主题（含 system 偏好），不必等进入设置页
  if (!settingsStore.loaded)
    try {
      await settingsStore.load();
    } catch (e) {
      reportError('app:settings', e);
      notify('app.startupFailed', 'error');
    }

  // 窗口启动时隐藏：等主题与持久化尺寸应用、首帧渲染完成后再显示，
  // 避免用户看到“居中 → 还原位置 → 还原尺寸”的连续跳动
  logDebug('app:settingsReady', {
    colorStyle: settingsStore.colorStyle,
    language: settingsStore.language,
    windowSize: settingsStore.windowSize,
  });
  await nextTick();
  try {
    await windowUseCases.show();
  } catch (e) {
    reportError('app:showWindow', e);
  }
  windowReady = true;

  const [pinned, platform, systemState] = await Promise.allSettled([
    appStore.loadPinned(),
    appStore.loadPlatform(),
    appStore.loadSystemState(),
  ]);
  if (pinned.status === 'rejected') reportError('app:loadPinned', pinned.reason);
  if (platform.status === 'rejected') reportError('app:loadPlatform', platform.reason);
  if (systemState.status === 'rejected') reportError('app:loadSystemState', systemState.reason);
  // 托盘"设置"菜单触发时跳转到设置页
  try {
    unlistenSettings = await appEvents.onSettingsRequested(() => {
      void router.push('/settings').catch(e => reportError('app:navigate', e));
    });
  } catch (e) {
    reportError('app:listenSettings', e);
  }
  // 托盘切换开机自启后同步设置状态并给出反馈
  try {
    unlistenAutoStart = await appEvents.onAutoStartChanged(enabled => {
      settingsStore
        .load()
        .then(() => {
          notify(enabled ? 'settings.autoStartOn' : 'settings.autoStartOff');
        })
        .catch(e => reportError('app:autoStartSync', e));
    });
  } catch (e) {
    reportError('app:listenAutoStart', e);
  }
  logDebug('app:listenersReady');
});

onUnmounted(() => {
  unlistenSettings?.();
  unlistenAutoStart?.();
});
</script>

<template>
  <ToastProvider :toast-manager :duration="1600">
    <!-- 跳到主内容：键盘用户按 Tab 的第一个落点 -->
    <a
      href="#main-content"
      class="sr-only focus:not-sr-only focus:absolute focus:left-3 focus:top-3 focus:z-[200] focus:rounded-lg focus:bg-canvas focus:px-3 focus:py-2 focus:text-sm focus:text-content focus:shadow-lg"
    >
      {{ t('a11y.skipToContent') }}
    </a>
    <!-- 整窗可拖：deep 让子树空白区都能拖动，button/input 等交互元素由 Tauri 自动保留点击 -->
    <div
      data-tauri-drag-region="deep"
      class="flex h-screen flex-col overflow-hidden rounded-lg bg-transparent text-content"
      @contextmenu.prevent
      @pointerdown.capture="onMiddleDown"
      @auxclick.capture="onAuxClick"
    >
      <AppTitleBar />
      <main id="main-content" tabindex="-1" class="flex min-h-0 flex-1 flex-col">
        <RouterView #default="{ Component, route: currentRoute }">
          <Transition name="v-transition-fade" mode="out-in">
            <KeepAlive>
              <component :is="Component" :key="currentRoute.name" class="min-h-0 flex-1" />
            </KeepAlive>
          </Transition>
        </RouterView>
      </main>
    </div>
    <AppToasts />
  </ToastProvider>
</template>
