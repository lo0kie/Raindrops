import { defineStore } from 'pinia';
import { ref } from 'vue';

import { platformUseCases, windowUseCases } from '@/composition/bootstrap';
import type { PlatformCapabilities } from '@/domain/entity/platform';
import { logDebug } from '@/presentation/logger';

// 应用 UI 状态：窗口固定状态
export const useAppStore = defineStore('app', () => {
  /** 窗口是否已固定（置顶 + 失焦不隐藏） */
  const pinned = ref(false);
  /** 「回到顶部」按钮是否可用（由历史页根据滚动位置更新） */
  const backToTopEnabled = ref(false);
  /** 历史页注册的回到顶部回调 */
  let backToTopHandler: (() => void) | null = null;
  /** 当前平台能力；加载失败时为 null，调用方按“全部支持”处理 */
  const platform = ref<PlatformCapabilities | null>(null);

  /**
   * 从后端加载当前平台能力信息，失败时置空交由调用方按“全部支持”处理。
   * @returns 无返回值（异步完成加载）
   */
  async function loadPlatform() {
    try {
      platform.value = await platformUseCases.capabilities();
      logDebug('app:platform', platform.value);
    } catch {
      platform.value = null;
    }
  }

  /**
   * 从后端回读窗口固定状态并同步到本地 ref。
   * @returns 无返回值（异步完成加载）
   */
  async function loadPinned() {
    pinned.value = await windowUseCases.loadPinned();
    logDebug('app:pinned', { pinned: pinned.value });
  }

  /**
   * 设置窗口固定状态（置顶 + 失焦不隐藏），已处于目标状态时跳过。
   * @param next - 目标固定状态，true 为固定
   * @returns 无返回值（状态未变化时直接返回）
   */
  async function setPinned(next: boolean) {
    if (pinned.value === next) return;
    await windowUseCases.setPinned(next);
    pinned.value = next;
    logDebug('app:setPinned', { pinned: next });
  }

  /**
   * 切换窗口固定状态，复用 setPinned 的幂等判断。
   * @returns 无返回值（异步完成切换）
   */
  async function togglePinned() {
    await setPinned(!pinned.value);
  }

  /**
   * 隐藏窗口；若当前处于固定状态则先解除固定再隐藏。
   * @returns 无返回值（异步完成隐藏）
   */
  async function hideWindow() {
    logDebug('app:hideWindow', { pinned: pinned.value });
    if (pinned.value) await setPinned(false);
    await windowUseCases.hide();
  }

  /**
   * 注册历史页提供的“回到顶部”回调，null 表示注销。
   * @param handler - 回到顶部回调函数，传 null 清除已注册回调
   * @returns 无返回值
   */
  function registerBackToTop(handler: (() => void) | null) {
    backToTopHandler = handler;
  }

  /**
   * 触发已注册的“回到顶部”回调，未注册时静默忽略。
   * @returns 无返回值
   */
  function triggerBackToTop() {
    backToTopHandler?.();
  }

  return {
    pinned,
    backToTopEnabled,
    platform,
    loadPlatform,
    loadPinned,
    setPinned,
    togglePinned,
    hideWindow,
    registerBackToTop,
    triggerBackToTop,
  };
});
