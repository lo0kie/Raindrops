// 领域实体：应用设置
import { DEFAULT_LAYOUT_CONTRACT, contractDefault, contractRange } from './settings-contract';

/**
 * 四套配色风格，取自开源项目 Files：
 * - glass：毛玻璃风格。
 * - finder：Finder 风格。
 * - nord：Nord 配色。
 * - dracula：Dracula 配色。
 */
export type ColorStyle = 'glass' | 'finder' | 'nord' | 'dracula';

/**
 * 界面语言：
 * - zh-CN：简体中文。
 * - system：跟随系统语言，目前都落到中文。
 */
export type Language = 'zh-CN' | 'system';

/** 界面字体；system 表示跟随系统，其余为系统字体家族名 */
export type FontFamily = string;

/**
 * 强调色来源：
 * - style：跟随当前配色风格自带的强调色。
 * - blue / violet / teal / rose：固定色，覆盖风格自带强调色。
 * - custom：使用 accentCustomColor 中的自定义十六进制颜色。
 */
export type AccentColor = 'style' | 'blue' | 'violet' | 'teal' | 'rose' | 'custom';

/** 强调色预设列表，用于类型守卫与设置页枚举 */
export const ACCENT_COLORS = ['style', 'blue', 'violet', 'teal', 'rose', 'custom'] as const;

/**
 * 判定取值是否为合法强调色。
 * @param value - 待判定的未知来源取值
 * @returns 命中 ACCENT_COLORS 时返回 true，并收窄为 AccentColor
 */
export function isAccentColor(value: unknown): value is AccentColor {
  return ACCENT_COLORS.some(color => color === value);
}

/** 十六进制颜色：接受 #rgb / #rrggbb，前缀可省略 */
const HEX_COLOR_PATTERN = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i;

/**
 * 规范化十六进制颜色：3 位缩写展开为 6 位，统一输出小写并补上 #。
 * @param value - 用户输入或持久化的颜色字符串
 * @returns 合法时返回 `#rrggbb`，非法返回 null
 */
export function normalizeHexColor(value: string): string | null {
  const match = HEX_COLOR_PATTERN.exec(value.trim());
  if (!match) return null;
  const hex = match[1]!.toLowerCase();
  return `#${hex.length === 3 ? [...hex].map(char => char.repeat(2)).join('') : hex}`;
}

/**
 * 窗口大小四档；中档维持原有 340×600：
 * - tiny / small / medium / large：由小到大，对应 WINDOW_SIZES 中的像素尺寸。
 */
export type WindowSizeMode = 'tiny' | 'small' | 'medium' | 'large';

/** 各窗口尺寸档位对应的像素宽高 */
export const WINDOW_SIZES: Record<WindowSizeMode, { width: number; height: number }> = {
  tiny: { width: 280, height: 480 },
  small: { width: 300, height: 520 },
  medium: { width: 340, height: 600 },
  large: { width: 400, height: 700 },
};

/** 应用设置快照；字段与 shared/settings.json 契约一一对应 */
export interface Settings {
  /** 配色风格档位 */
  colorStyle: ColorStyle;
  /** 排版预设 id（参数在 shared/layouts.json） */
  layout: string;
  /** 历史条目保留数量上限，超出后淘汰最旧的非置顶条目 */
  maxItems: number;
  /** 是否随系统开机自启 */
  autoStart: boolean;
  /** 是否启用 Windows Acrylic / Mica 原生背景模糊 */
  backgroundBlur: boolean;
  /** 界面语言 */
  language: Language;
  /** 显示窗口时定位到鼠标所在位置 */
  showAtCursor: boolean;
  /** 正文文字大小（px） */
  fontSize: number;
  /** 卡片圆角（px） */
  cornerRadius: number;
  /** 历史列表行间距（px） */
  listGap: number;
  /** 列表内容左右边距（px） */
  listPadding: number;
  /** 显示 / 隐藏窗口的全局快捷键，如 Ctrl+Shift+V */
  toggleShortcut: string;
  /** 隐藏托盘图标（可通过快捷键或设置页恢复） */
  hideTrayIcon: boolean;
  /** 是否在悬浮时显示全文 / 图片预览 */
  showHoverPreview: boolean;
  /** 窗口大小档位 */
  windowSize: WindowSizeMode;
  /** 紧凑排列：压缩内边距，操作收进悬浮菜单 */
  compactList: boolean;
  /** 卡片正文最大行数 */
  contentMaxLines: number;
  /** 历史页顶部搜索栏 */
  showSearchBar: boolean;
  /** 历史页底部筛选 / 回到顶部栏 */
  showBottomBar: boolean;
  /** 粘贴条目后把它移到列表最前 */
  moveToFrontOnPaste: boolean;
  /** 强调色预设，覆盖主题自带的 accent */
  accentColor: AccentColor;
  /** 自定义强调色（#rrggbb），仅在 accentColor 为 custom 时生效 */
  accentCustomColor: string;
  /** 界面字体预设 */
  fontFamily: FontFamily;
}

/** JS number 能精确表示的最大整数；后端 i64 解析可覆盖该范围 */
export const MAX_ITEMS_LIMIT = Number.MAX_SAFE_INTEGER;

/** 默认值来自 shared/settings.json；排版字段来自 shared/layouts.json 的默认预设 */
export const DEFAULT_SETTINGS: Settings = {
  colorStyle: contractDefault<ColorStyle>('colorStyle'),
  layout: contractDefault<string>('layout'),
  maxItems: contractDefault<number>('maxItems'),
  autoStart: contractDefault<boolean>('autoStart'),
  backgroundBlur: contractDefault<boolean>('backgroundBlur'),
  language: contractDefault<Language>('language'),
  showAtCursor: contractDefault<boolean>('showAtCursor'),
  fontSize: DEFAULT_LAYOUT_CONTRACT.fontSize,
  cornerRadius: DEFAULT_LAYOUT_CONTRACT.cornerRadius,
  listGap: DEFAULT_LAYOUT_CONTRACT.listGap,
  listPadding: DEFAULT_LAYOUT_CONTRACT.listPadding,
  toggleShortcut: contractDefault<string>('toggleShortcut'),
  hideTrayIcon: contractDefault<boolean>('hideTrayIcon'),
  showHoverPreview: contractDefault<boolean>('showHoverPreview'),
  windowSize: contractDefault<WindowSizeMode>('windowSize'),
  compactList: DEFAULT_LAYOUT_CONTRACT.compactList,
  contentMaxLines: DEFAULT_LAYOUT_CONTRACT.contentMaxLines,
  showSearchBar: contractDefault<boolean>('showSearchBar'),
  showBottomBar: contractDefault<boolean>('showBottomBar'),
  moveToFrontOnPaste: contractDefault<boolean>('moveToFrontOnPaste'),
  accentColor: contractDefault<AccentColor>('accentColor'),
  accentCustomColor: contractDefault<string>('accentCustomColor'),
  fontFamily: DEFAULT_LAYOUT_CONTRACT.fontFamily,
};

/** 正文文字大小的合法区间 */
export const FONT_SIZE_RANGE = contractRange('fontSize');
/** 卡片圆角的合法区间 */
export const CORNER_RADIUS_RANGE = contractRange('cornerRadius');
/** 历史列表行间距的合法区间 */
export const LIST_GAP_RANGE = contractRange('listGap');
/** 列表内容左右边距的合法区间 */
export const LIST_PADDING_RANGE = contractRange('listPadding');
/** 卡片正文最大行数的合法区间 */
export const CONTENT_MAX_LINES_RANGE = contractRange('contentMaxLines');

/** 配色风格列表，用于类型守卫与设置页枚举 */
export const COLOR_STYLES = ['glass', 'finder', 'nord', 'dracula'] as const;

/**
 * 判定取值是否为合法配色风格。
 * @param value - 待判定的未知来源取值
 * @returns 命中 COLOR_STYLES 时返回 true，并收窄为 ColorStyle
 */
export function isColorStyle(value: unknown): value is ColorStyle {
  return COLOR_STYLES.some(style => style === value);
}

/** 可选界面语言列表 */
export const LANGUAGES = ['zh-CN', 'system'] as const;

/**
 * 判定取值是否为合法界面语言。
 * @param value - 待判定的未知来源取值
 * @returns 命中 LANGUAGES 时返回 true，并收窄为 Language
 */
export function isLanguage(value: unknown): value is Language {
  return LANGUAGES.some(language => language === value);
}

/** 窗口尺寸档位列表，用于类型守卫与设置页枚举 */
export const WINDOW_SIZE_MODES = ['tiny', 'small', 'medium', 'large'] as const;

/**
 * 判定取值是否为合法窗口尺寸档位。
 * @param value - 待判定的未知来源取值
 * @returns 命中 WINDOW_SIZE_MODES 时返回 true，并收窄为 WindowSizeMode
 */
export function isWindowSizeMode(value: unknown): value is WindowSizeMode {
  return WINDOW_SIZE_MODES.some(mode => mode === value);
}
