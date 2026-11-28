import { defineStore } from 'pinia';
import { ref } from 'vue';

import { platformUseCases, systemUseCases, windowUseCases } from '@/composition/bootstrap';
import type { PlatformCapabilities } from '@/domain/entity/platform';
import { logDebug } from '@/presentation/logger';
import { notify } from '@/presentation/toast';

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
  /** 当前进程是否已提权为管理员 */
  const isElevated = ref(false);
  /** Win+V 是否已让位给本应用（系统剪贴板历史关闭） */
  const isWinVOptimized = ref(false);
  /** 提权自启任务是否已安装 */
  const isElevatedAutostart = ref(false);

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
   * 从后端加载 Windows 系统集成状态（提权身份 / Win+V 让位 / 提权自启）。
   * @returns 无返回值（异步完成加载）
   */
  async function loadSystemState() {
    const [elevated, winV, elevatedAutostart] = await Promise.all([
      systemUseCases.isElevated(),
      systemUseCases.isWinVOptimized(),
      systemUseCases.isElevatedAutostartEnabled(),
    ]);
    isElevated.value = elevated;
    isWinVOptimized.value = winV;
    isElevatedAutostart.value = elevatedAutostart;
    logDebug('app:systemState', { elevated, winV, elevatedAutostart });
  }

  /**
   * 让位/恢复 Win+V。改动注册表后重启资源管理器使其立即生效。
   * @param enable - true 让位给本应用，false 恢复系统默认
   * @returns 无返回值（失败抛给调用方提示）
   */
  async function setWinVOptimized(enable: boolean) {
    const changed = await systemUseCases.setWinVOptimized(enable);
    if (changed) await systemUseCases.restartExplorer();
    isWinVOptimized.value = enable;
  }

  /**
   * 开关提权自启（管理员令牌下直接装任务，否则弹 UAC 走 helper）。
   * @param enable - true 安装最高权限登录任务
   * @returns 无返回值（失败抛给调用方提示）
   */
  async function setElevatedAutostart(enable: boolean) {
    await systemUseCases.setElevatedAutostart(enable);
    isElevatedAutostart.value = enable;
    if (enable) isElevated.value = await systemUseCases.isElevated();
  }

  /**
   * 以管理员身份重启应用。UAC 取消时抛错，当前进程保持运行。
   * @returns 无返回值
   */
  async function restartAsAdmin() {
    try {
      await systemUseCases.restartAsAdmin();
    } catch (e) {
      notify('settings.elevationCancelled', 'error');
      throw e;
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
    isElevated,
    isWinVOptimized,
    isElevatedAutostart,
    loadPlatform,
    loadSystemState,
    setWinVOptimized,
    setElevatedAutostart,
    restartAsAdmin,
    loadPinned,
    setPinned,
    togglePinned,
    hideWindow,
    registerBackToTop,
    triggerBackToTop,
  };
});
