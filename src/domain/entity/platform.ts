// 平台能力：只描述当前系统支持什么，不包含具体实现
/** 当前运行环境的平台能力快照，供上层按能力裁剪功能 */
export interface PlatformCapabilities {
  /** 操作系统标识，如 windows / macos / linux */
  os: string;
  /** 是否支持读取剪贴板并模拟粘贴 */
  pasteSupported: boolean;
  /** 是否支持获取鼠标光标位置用于定位窗口 */
  cursorPositionSupported: boolean;
  /** 是否支持窗口模糊 / 亚克力等视觉效果 */
  windowEffectsSupported: boolean;
  /** 平台默认的显示 / 隐藏快捷键 */
  defaultShortcut: string;
  /** 平台默认快捷键所用的修饰键，如 Ctrl / Command */
  shortcutModifier: string;
}
