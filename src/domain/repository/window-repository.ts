// 领域端口：窗口控制能力，具体实现由 infrastructure 提供。
import type { WindowSizeMode } from '@/domain/entity/settings';

/** 窗口控制端口 */
export interface WindowRepository {
  /**
   * 读取窗口是否置顶。
   * @returns 置顶返回 true，否则 false
   */
  isPinned(): Promise<boolean>;
  /**
   * 设置窗口置顶状态。
   * @param pinned - true 置顶，false 取消置顶
   * @returns 无返回
   */
  setPinned(pinned: boolean): Promise<void>;
  /**
   * 前端首帧就绪后显示窗口（窗口启动时隐藏）。
   * @returns 无返回
   */
  show(): Promise<void>;
  /**
   * 隐藏窗口。
   * @returns 无返回
   */
  hide(): Promise<void>;
  /**
   * 开关窗口背景模糊（Acrylic / Mica）。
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
   * animate=true 用于设置页切换；启动恢复用 false。
   * @param size - 目标窗口尺寸档位
   * @param animate - 是否以动画过渡，缺省为 false
   * @returns 无返回
   */
  setWindowSize(size: WindowSizeMode, animate?: boolean): Promise<void>;
}
