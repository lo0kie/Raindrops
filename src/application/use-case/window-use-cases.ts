// 应用层用例：窗口控制，只依赖 domain 端口。
import type { WindowSizeMode } from '@/domain/entity/settings';
import type { WindowRepository } from '@/domain/repository/window-repository';

/** 窗口控制用例集合 */
export interface WindowUseCases {
  /**
   * 读取窗口是否处于置顶状态。
   * @returns 置顶返回 true，否则 false
   */
  loadPinned(): Promise<boolean>;
  /**
   * 设置窗口置顶状态。
   * @param pinned - true 置顶，false 取消置顶
   * @returns 无返回
   */
  setPinned(pinned: boolean): Promise<void>;
  /**
   * 显示窗口。
   * @returns 无返回
   */
  show(): Promise<void>;
  /**
   * 隐藏窗口。
   * @returns 无返回
   */
  hide(): Promise<void>;
  /**
   * 开关窗口背景模糊。
   * @param enabled - true 开启模糊，false 关闭
   * @returns 无返回
   */
  setBlur(enabled: boolean): Promise<void>;
  /**
   * 更新显示/隐藏窗口的全局快捷键。
   * @param shortcut - 新的快捷键字符串，如 Ctrl+Shift+V
   * @returns 无返回
   */
  setToggleShortcut(shortcut: string): Promise<void>;
  /**
   * 切换窗口尺寸档位；animate 用于设置页切换时的过渡。
   * @param size - 目标窗口尺寸档位
   * @param animate - 是否以动画过渡，缺省为 false
   * @returns 无返回
   */
  setWindowSize(size: WindowSizeMode, animate?: boolean): Promise<void>;
}

/**
 * 组装窗口用例：窗口控制全部委托给仓储，loadPinned 对应底层的置顶状态查询。
 * @param repo - 窗口控制仓储端口
 * @returns 可注入 UI 的窗口用例集合
 */
export function createWindowUseCases(repo: WindowRepository): WindowUseCases {
  return {
    loadPinned: () => repo.isPinned(),
    setPinned: pinned => repo.setPinned(pinned),
    show: () => repo.show(),
    hide: () => repo.hide(),
    setBlur: enabled => repo.setBlur(enabled),
    setToggleShortcut: shortcut => repo.setToggleShortcut(shortcut),
    setWindowSize: (size, animate) => repo.setWindowSize(size, animate),
  };
}
