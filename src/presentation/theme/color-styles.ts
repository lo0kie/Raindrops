// 配色风格注册表：内置配色数据在 color-styles.json，这里只做类型校验与运行时应用。
import {
  COLOR_STYLES,
  normalizeHexColor,
  type AccentColor,
  type ColorStyle,
  type FontFamily,
} from '@/domain/entity/settings';

import colorStylesFile from './color-styles.json' with { type: 'json' };

/** 配色风格必须提供的 CSS 变量集合 */
export const COLOR_TOKENS = [
  '--color-window',
  '--color-canvas',
  '--color-surface',
  '--color-surface-hover',
  '--color-control',
  '--color-control-hover',
  '--color-border',
  '--color-content',
  '--color-content-muted',
  '--color-accent',
] as const;

export type ColorToken = (typeof COLOR_TOKENS)[number];

/** 一套配色风格的完整定义：标识、文案 key、色彩模式与 token 值 */
export interface ColorStyleDefinition {
  /** 配色风格唯一标识，对应设置里的 ColorStyle */
  id: ColorStyle;
  /** i18n key，供设置页显示 */
  labelKey: string;
  /** 色彩模式，决定原生控件与表单的明暗外观 */
  colorScheme: 'light' | 'dark';
  /** 该风格覆盖的 CSS 变量值集合 */
  tokens: Record<ColorToken, string>;
  /** 关闭模糊或窗口失焦时的实色覆盖，避免半透明卡片露出底层 */
  opaqueTokens: Partial<Record<ColorToken, string>>;
}

/** color-styles.json 的原始结构：id 先按字符串读取，再对照 COLOR_STYLES 校验 */
interface RawColorStyleDefinition extends Omit<ColorStyleDefinition, 'id' | 'opaqueTokens'> {
  id: string;
  opaqueTokens?: Partial<Record<ColorToken, string>>;
}

interface ColorStyleFile {
  version: number;
  defaultStyle: string;
  colorStyles: RawColorStyleDefinition[];
}

const file = colorStylesFile as ColorStyleFile;
if (file.version !== 1) throw new Error(`color-styles.json 版本不支持: ${file.version}`);

/**
 * 校验原始配色定义并补全可选字段；未注册 id 或缺失 token 直接抛错，避免运行时出现半套配色。
 * @param style - color-styles.json 中的原始条目
 * @returns 校验通过的配色定义，opaqueTokens 缺省为空对象
 */
function toColorStyleDefinition(style: RawColorStyleDefinition): ColorStyleDefinition {
  const id = COLOR_STYLES.find(mode => mode === style.id);
  if (!id) throw new Error(`color-styles.json 包含未注册的配色 id: ${style.id}`);
  const missing = COLOR_TOKENS.find(token => !style.tokens[token]);
  if (missing) throw new Error(`color-styles.json 配色 ${style.id} 缺少 token: ${missing}`);
  return { ...style, id, opaqueTokens: style.opaqueTokens ?? {} };
}

/** 内置配色风格列表；新增配色只需修改 color-styles.json，并同步设置契约 */
export const COLOR_STYLE_LIST: readonly ColorStyleDefinition[] = file.colorStyles.map(toColorStyleDefinition);
if (COLOR_STYLE_LIST.length === 0) throw new Error('color-styles.json 至少需要一个配色风格');

/** 配色 id 未命中时的兜底风格 */
export const DEFAULT_COLOR_STYLE =
  COLOR_STYLE_LIST.find(style => style.id === file.defaultStyle) ?? COLOR_STYLE_LIST[0]!;

/** 强调色预设：浅色风格用深一档保证文字与白底可读，深色风格用亮一档保持通透 */
const ACCENT_COLOR_VALUES: Record<
  Exclude<AccentColor, 'style' | 'custom'>,
  Record<ColorStyleDefinition['colorScheme'], string>
> = {
  blue: { light: '#2563eb', dark: '#7aa2ff' },
  violet: { light: '#7c3aed', dark: '#b79cff' },
  teal: { light: '#0f766e', dark: '#4fd1c5' },
  rose: { light: '#be123c', dark: '#ff8fab' },
};

/** 系统默认字体栈；选择具体字体时把它放在最前面 */
export const SYSTEM_FONT_STACK =
  '"Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", ui-sans-serif, system-ui, sans-serif';

/**
 * 类型守卫：只接受已注册的配色 id，拒绝任意字符串。
 * @param value - 待校验的未知值
 * @returns 是已注册配色 id 时返回 true，并收窄为 ColorStyle
 */
export function isColorStyleId(value: unknown): value is ColorStyle {
  return COLOR_STYLE_LIST.some(style => style.id === value);
}

/**
 * 把配色 token 写进动态样式表，CSS 只保留布局与 no-blur 覆盖。
 * @param styleId - 目标配色 id，未注册时回退到默认风格
 * @param accentColor - 强调色配置，style 表示沿用风格自带 accent，custom 使用自定义色
 * @param customAccent - 自定义强调色，仅 accentColor 为 custom 时读取；非法值回退到风格色
 * @returns 无返回值
 */
export function applyColorStyle(styleId: ColorStyle, accentColor: AccentColor = 'style', customAccent = '') {
  const style = COLOR_STYLE_LIST.find(item => item.id === styleId) ?? DEFAULT_COLOR_STYLE;
  document.documentElement.setAttribute('data-color-style', style.id);

  const styleElId = 'app-color-style-tokens';
  let element = document.getElementById(styleElId) as HTMLStyleElement | null;
  if (!element) {
    element = document.createElement('style');
    element.id = styleElId;
    document.head.appendChild(element);
  }
  const tokens = Object.entries(style.tokens)
    .map(([token, value]) => `${token}: ${value};`)
    .join(' ');
  const accentValue =
    accentColor === 'custom'
      ? normalizeHexColor(customAccent)
      : accentColor === 'style'
        ? ''
        : ACCENT_COLOR_VALUES[accentColor][style.colorScheme];
  const accent = accentValue ? `--color-accent: ${accentValue};` : '';
  // 实色覆盖与配色一起生成，tailwind.css 不再为每套配色维护一份色值
  const opaqueTokens = Object.entries(style.opaqueTokens)
    .map(([token, value]) => `${token}: ${value};`)
    .join(' ');
  const opaqueRule = opaqueTokens
    ? `:root[data-color-style='${style.id}']:is(.no-blur, .window-inactive) { ${opaqueTokens} }`
    : '';
  // 用 :root 规则而不是 inline style，确保 .no-blur / .window-inactive 能覆盖
  element.textContent = `:root { color-scheme: ${style.colorScheme}; ${tokens} ${accent} } ${opaqueRule}`;
}

/**
 * 把字体栈写进 CSS 变量，组件只沿用 --font-sans。
 * @param fontFamily - 字体族选项，system 或空值时使用系统默认字体栈
 * @returns 无返回值
 */
export function applyFontFamily(fontFamily: FontFamily) {
  const family = fontFamily.trim();
  const stack =
    !family || family === 'system'
      ? SYSTEM_FONT_STACK
      : `"${family.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}", ${SYSTEM_FONT_STACK}`;
  document.documentElement.style.setProperty('--font-sans', stack);
}

/**
 * 字号设置：Tailwind 的文字工具类走 --text-* 变量，覆盖变量即可只改文字不改间距。
 * 14px 对应默认值（sm 14/21、xs 12/17），与 tailwind.css 中的初始定义一致。
 * @param fontSize - 基准字号像素值，xs 自动取比它小 2px 且不低于 11px
 * @returns 无返回值
 */
export function applyFontScale(fontSize: number) {
  const root = document.documentElement;
  const xs = Math.max(11, fontSize - 2);
  root.style.setProperty('--text-sm', `${fontSize}px`);
  root.style.setProperty('--text-sm--line-height', `${Math.round(fontSize * 1.45)}px`);
  root.style.setProperty('--text-xs', `${xs}px`);
  root.style.setProperty('--text-xs--line-height', `${Math.round(xs * 1.4)}px`);
}

/**
 * 卡片圆角设置：覆盖 Tailwind 的 --radius-lg，所有 rounded-lg 元素（卡片、输入框、弹层）统一跟随。
 * @param radius - 圆角像素值
 * @returns 无返回值
 */
export function applyCornerRadius(radius: number) {
  document.documentElement.style.setProperty('--radius-lg', `${radius}px`);
}

/**
 * 列表行间距设置：设置页与历史列表共用这一变量。
 * @param gap - 行间距像素值
 * @returns 无返回值
 */
export function applyListGap(gap: number) {
  document.documentElement.style.setProperty('--list-gap', `${gap}px`);
}

/**
 * 列表左右边距设置：设置页与历史列表共用这一变量。
 * @param padding - 左右边距像素值
 * @returns 无返回值
 */
export function applyListPadding(padding: number) {
  document.documentElement.style.setProperty('--list-padding', `${padding}px`);
}
