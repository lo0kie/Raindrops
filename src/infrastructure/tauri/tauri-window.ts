// Infrastructure：窗口控制的 Tauri IPC 适配（固定/置顶状态）。
import { invoke } from '@tauri-apps/api/core';
import { LogicalSize } from '@tauri-apps/api/dpi';
import { getCurrentWindow } from '@tauri-apps/api/window';

import { WINDOW_SIZES, type WindowSizeMode } from '@/domain/entity/settings';
import type { WindowRepository } from '@/domain/repository/window-repository';

/**
 * 前端首帧就绪后显示主窗口；窗口启动时由 Rust 侧以隐藏状态创建。
 * @returns 无返回
 */
export function showMainWindow(): Promise<void> {
  return invoke<void>('show_main_window');
}

/**
 * 读取窗口是否已固定。
 * @returns 已固定返回 true，否则 false
 */
export function isWindowPinned(): Promise<boolean> {
  return invoke<boolean>('is_window_pinned');
}

/**
 * 设置窗口固定：置顶且失焦不隐藏。
 * @param pinned - true 固定窗口，false 取消固定
 * @returns 无返回
 */
export function setWindowPinned(pinned: boolean): Promise<void> {
  return invoke<void>('set_window_pinned', { pinned });
}

/**
 * 修改显示 / 隐藏窗口的全局快捷键。
 * @param shortcut - 新的快捷键字符串，如 Ctrl+Shift+V
 * @returns 无返回
 */
export function setToggleShortcut(shortcut: string): Promise<void> {
  return invoke<void>('set_toggle_shortcut', { shortcut });
}

/**
 * 开启 / 关闭 Windows Acrylic / Mica 原生背景模糊。
 * @param enabled - true 开启，false 关闭
 * @returns 无返回
 */
export function setWindowBlur(enabled: boolean): Promise<void> {
  return invoke<void>('set_window_blur', { enabled });
}

/** 缩放动画令牌：新调用作废旧动画，避免两轮 resize 交错导致抽动 */
let resizeToken = 0;

/**
 * 应用窗口尺寸；保持左上角位置，animate 时逐帧缩放。
 * @param size - 目标尺寸档位，取自 WINDOW_SIZES
 * @param animate - 是否以 160ms 动画过渡，缺省为 false
 * @returns 无返回
 */
export async function applyWindowSize(size: WindowSizeMode, animate = false): Promise<void> {
  const target = WINDOW_SIZES[size];
  const window = getCurrentWindow();
  const token = ++resizeToken;

  if (!animate) {
    await window.setSize(new LogicalSize(target.width, target.height));
    return;
  }

  const [physical, scale] = await Promise.all([window.innerSize(), window.scaleFactor()]);
  const startWidth = physical.width / scale;
  const startHeight = physical.height / scale;
  const duration = 160;
  const start = performance.now();

  await new Promise<void>(resolve => {
    /**
     * 每帧先检查 token，旧动画发现被顶替就提前收尾。
     * @param now - requestAnimationFrame 提供的时间戳（ms）
     * @returns 无返回
     */
    const step = async (now: number) => {
      if (token !== resizeToken) {
        resolve();
        return;
      }
      const progress = Math.min(1, (now - start) / duration);
      const eased = 1 - (1 - progress) ** 3;
      const width = Math.round(startWidth + (target.width - startWidth) * eased);
      const height = Math.round(startHeight + (target.height - startHeight) * eased);
      // 等 IPC 完成再排下一帧，避免尺寸命令堆积造成抽动
      await window.setSize(new LogicalSize(width, height));
      if (progress < 1) requestAnimationFrame(step);
      else resolve();
    };
    requestAnimationFrame(step);
  });
}

/** Tauri 窗口控制仓储：实现 domain WindowRepository */
export class TauriWindowRepository implements WindowRepository {
  /**
   * 读取窗口固定状态。
   * @returns 已固定返回 true，否则 false
   */
  isPinned(): Promise<boolean> {
    return isWindowPinned();
  }

  /**
   * 设置窗口固定状态。
   * @param pinned - true 固定窗口，false 取消固定
   * @returns 无返回
   */
  setPinned(pinned: boolean): Promise<void> {
    return setWindowPinned(pinned);
  }

  /**
   * 显示主窗口。
   * @returns 无返回
   */
  show(): Promise<void> {
    return showMainWindow();
  }

  /**
   * 隐藏当前窗口。
   * @returns 无返回
   */
  hide(): Promise<void> {
    return getCurrentWindow().hide();
  }

  /**
   * 开关窗口背景模糊。
   * @param enabled - true 开启，false 关闭
   * @returns 无返回
   */
  setBlur(enabled: boolean): Promise<void> {
    return setWindowBlur(enabled);
  }

  /**
   * 更新全局显示 / 隐藏快捷键。
   * @param shortcut - 新的快捷键字符串
   * @returns 无返回
   */
  setToggleShortcut(shortcut: string): Promise<void> {
    return invoke<void>('set_toggle_shortcut', { shortcut });
  }

  /**
   * 调整窗口尺寸档位。
   * @param size - 目标尺寸档位
   * @param animate - 是否以动画过渡，缺省为 false
   * @returns 无返回
   */
  setWindowSize(size: WindowSizeMode, animate = false): Promise<void> {
    return applyWindowSize(size, animate);
  }
}
