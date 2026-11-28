// 设置项下拉注册表：Record 会强制覆盖联合类型中的每一种取值。
import type { AccentColor, WindowSizeMode } from '@/domain/entity/settings';

/** 强调色取值到 i18n 文案 key 的映射，satisfies 保证覆盖全部取值 */
const ACCENT_LABEL_KEYS = {
  style: 'settings.accentStyle',
  blue: 'settings.accentBlue',
  violet: 'settings.accentViolet',
  teal: 'settings.accentTeal',
  rose: 'settings.accentRose',
  custom: 'settings.accentCustom',
} satisfies Record<AccentColor, string>;

/**
 * 强调色下拉选项，由文案映射表自动生成。
 */
export const ACCENT_OPTIONS: ReadonlyArray<{
  /** 选项对应的强调色设置值 */
  value: AccentColor;
  /** 选项的 i18n 文案 key */
  labelKey: string;
}> = (Object.keys(ACCENT_LABEL_KEYS) as AccentColor[]).map(value => ({ value, labelKey: ACCENT_LABEL_KEYS[value] }));

/** 窗口尺寸取值到 i18n 文案 key 的映射，satisfies 保证覆盖全部取值 */
const WINDOW_SIZE_LABEL_KEYS = {
  tiny: 'settings.windowSizeTiny',
  small: 'settings.windowSizeSmall',
  medium: 'settings.windowSizeMedium',
  large: 'settings.windowSizeLarge',
} satisfies Record<WindowSizeMode, string>;

/** 窗口尺寸下拉选项，由文案映射表自动生成 */
export const WINDOW_SIZE_OPTIONS: ReadonlyArray<{
  /** 选项对应的窗口尺寸设置值 */
  value: WindowSizeMode;
  /** 选项的 i18n 文案 key */
  labelKey: string;
}> = (Object.keys(WINDOW_SIZE_LABEL_KEYS) as WindowSizeMode[]).map(value => ({
  value,
  labelKey: WINDOW_SIZE_LABEL_KEYS[value],
}));
