// 前端国际化：语言包注册表。新增语言时只需加 JSON 与 LOCALES 条目。
import { createI18n } from 'vue-i18n';

import type { Language } from '@/domain/entity/settings';

import zhCN from './locales/zh-CN.json' with { type: 'json' };

/** 语言包注册表：key 为 locale 码，值为显示文案 key 与消息对象 */
const LOCALES = {
  'zh-CN': {
    labelKey: 'settings.locales.zhCN',
    messages: zhCN,
  },
} as const;

/** 已注册语言码的联合类型，由 LOCALES 推导避免手写枚举 */
export type LocaleCode = keyof typeof LOCALES;

/** 未注册或探测失败时使用的兜底 locale */
const DEFAULT_LOCALE: LocaleCode = 'zh-CN';

/**
 * 语言下拉选项由注册表自动生成，system 走浏览器语言探测。
 */
export const LANGUAGE_OPTIONS: ReadonlyArray<{
  /** 选项对应的语言设置值 */
  value: Language;
  /** 选项的 i18n 文案 key */
  labelKey: string;
}> = [
  ...(Object.keys(LOCALES) as LocaleCode[]).map(code => ({
    value: code,
    labelKey: LOCALES[code].labelKey,
  })),
  { value: 'system', labelKey: 'settings.locales.system' },
];

/**
 * 把设置里的语言解析成实际 locale；system 时探测浏览器语言，未命中都回退中文。
 * @param language - 用户选择的语言设置值
 * @returns 已注册的实际 locale 码
 */
export function resolveLocale(language: Language): LocaleCode {
  if (language !== 'system') return language;
  const preferred = navigator.language;
  return preferred in LOCALES ? (preferred as LocaleCode) : DEFAULT_LOCALE;
}

/** i18n 实例；未注册或探测失败的语言统一回退中文 */
export const i18n = createI18n({
  legacy: false,
  locale: DEFAULT_LOCALE,
  fallbackLocale: DEFAULT_LOCALE,
  messages: Object.fromEntries(Object.entries(LOCALES).map(([code, locale]) => [code, locale.messages])),
});
