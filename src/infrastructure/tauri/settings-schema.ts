// 设置项注册表：存储键、默认值、解析与序列化集中在这里。
// 新增设置只需扩展 Settings 类型并补一条定义，仓储与 store 无需增加分支。
import {
  DEFAULT_SETTINGS,
  CONTENT_MAX_LINES_RANGE,
  CORNER_RADIUS_RANGE,
  FONT_SIZE_RANGE,
  LIST_GAP_RANGE,
  LIST_PADDING_RANGE,
  isAccentColor,
  isLanguage,
  isColorStyle,
  isWindowSizeMode,
  normalizeHexColor,
  type Settings,
} from '@/domain/entity/settings';
import { contractKey } from '@/domain/entity/settings-contract';

/** 单个设置项的存储契约：解析失败一律回退默认值，避免脏值流进领域层 */
interface SettingDefinition<K extends keyof Settings = keyof Settings> {
  /** 后端持久化使用的键名 */
  storageKey: string;
  /**
   * 把后端字符串解析为设置值，非法值回退默认值。
   * @param raw - 后端返回的原始字符串，缺失时为 undefined
   * @returns 通过校验的设置值
   */
  parse(raw: string | undefined): Settings[K];
  /**
   * 把设置值序列化为后端接受的字符串。
   * @param value - 待写入的设置值
   * @returns 可直接持久化的字符串
   */
  serialize(value: Settings[K]): string;
}

/** 映射类型保证 Settings 的每个字段都必须登记一条定义 */
type SettingsSchema = { [K in keyof Settings]: SettingDefinition<K> };

/** 设置项到存储键、解析与序列化规则的映射表 */
export const SETTINGS_SCHEMA: SettingsSchema = {
  colorStyle: {
    storageKey: contractKey('colorStyle'),
    parse: raw => (isColorStyle(raw) ? raw : DEFAULT_SETTINGS.colorStyle),
    serialize: value => value,
  },
  layout: {
    storageKey: contractKey('layout'),
    // 未知 id 回退默认；预设参数由 layouts.ts 按 id 读取
    parse: raw => (raw && raw.length <= 32 ? raw : DEFAULT_SETTINGS.layout),
    serialize: value => value,
  },
  maxItems: {
    storageKey: contractKey('maxItems'),
    parse: raw => {
      const value = Number(raw);
      return Number.isInteger(value) && value > 0 ? value : DEFAULT_SETTINGS.maxItems;
    },
    serialize: value => String(value),
  },
  autoStart: {
    storageKey: contractKey('autoStart'),
    parse: raw => raw === 'true',
    serialize: value => String(value),
  },
  backgroundBlur: {
    storageKey: contractKey('backgroundBlur'),
    parse: raw => raw !== 'false',
    serialize: value => String(value),
  },
  language: {
    storageKey: contractKey('language'),
    parse: raw => (isLanguage(raw) ? raw : DEFAULT_SETTINGS.language),
    serialize: value => value,
  },
  showAtCursor: {
    storageKey: contractKey('showAtCursor'),
    parse: raw => raw === 'true',
    serialize: value => String(value),
  },
  fontSize: {
    storageKey: contractKey('fontSize'),
    parse: raw => {
      const value = Number(raw);
      return Number.isInteger(value) && value >= FONT_SIZE_RANGE.min && value <= FONT_SIZE_RANGE.max
        ? value
        : DEFAULT_SETTINGS.fontSize;
    },
    serialize: value => String(value),
  },
  cornerRadius: {
    storageKey: contractKey('cornerRadius'),
    parse: raw => {
      const value = Number(raw);
      return Number.isInteger(value) && value >= CORNER_RADIUS_RANGE.min && value <= CORNER_RADIUS_RANGE.max
        ? value
        : DEFAULT_SETTINGS.cornerRadius;
    },
    serialize: value => String(value),
  },
  showHoverPreview: {
    storageKey: contractKey('showHoverPreview'),
    parse: raw => raw !== 'false',
    serialize: value => String(value),
  },
  windowSize: {
    storageKey: contractKey('windowSize'),
    parse: raw => (isWindowSizeMode(raw) ? raw : DEFAULT_SETTINGS.windowSize),
    serialize: value => value,
  },
  compactList: {
    storageKey: contractKey('compactList'),
    parse: raw => raw === 'true',
    serialize: value => String(value),
  },
  showSearchBar: {
    storageKey: contractKey('showSearchBar'),
    parse: raw => raw !== 'false',
    serialize: value => String(value),
  },
  showBottomBar: {
    storageKey: contractKey('showBottomBar'),
    parse: raw => raw !== 'false',
    serialize: value => String(value),
  },
  moveToFrontOnPaste: {
    storageKey: contractKey('moveToFrontOnPaste'),
    parse: raw => raw !== 'false',
    serialize: value => String(value),
  },
  accentColor: {
    storageKey: contractKey('accentColor'),
    parse: raw => (isAccentColor(raw) ? raw : DEFAULT_SETTINGS.accentColor),
    serialize: value => value,
  },
  accentCustomColor: {
    storageKey: contractKey('accentCustomColor'),
    parse: raw => normalizeHexColor(raw ?? '') ?? DEFAULT_SETTINGS.accentCustomColor,
    serialize: value => value,
  },
  fontFamily: {
    storageKey: contractKey('fontFamily'),
    parse: raw => raw || DEFAULT_SETTINGS.fontFamily,
    serialize: value => value,
  },
  hideTrayIcon: {
    storageKey: contractKey('hideTrayIcon'),
    parse: raw => raw === 'true',
    serialize: value => String(value),
  },
  toggleShortcut: {
    storageKey: contractKey('toggleShortcut'),
    parse: raw => (raw && raw.trim() ? raw : DEFAULT_SETTINGS.toggleShortcut),
    serialize: value => value,
  },
  listGap: {
    storageKey: contractKey('listGap'),
    parse: raw => {
      const value = Number(raw);
      return Number.isInteger(value) && value >= LIST_GAP_RANGE.min && value <= LIST_GAP_RANGE.max
        ? value
        : DEFAULT_SETTINGS.listGap;
    },
    serialize: value => String(value),
  },
  listPadding: {
    storageKey: contractKey('listPadding'),
    parse: raw => {
      const value = Number(raw);
      return Number.isInteger(value) && value >= LIST_PADDING_RANGE.min && value <= LIST_PADDING_RANGE.max
        ? value
        : DEFAULT_SETTINGS.listPadding;
    },
    serialize: value => String(value),
  },
  contentMaxLines: {
    storageKey: contractKey('contentMaxLines'),
    parse: raw => {
      // 旧版本可能存过区间外的值：按新范围收敛，而不是回退默认值
      const value = Number(raw);
      if (!Number.isFinite(value)) return DEFAULT_SETTINGS.contentMaxLines;
      return Math.min(Math.max(Math.round(value), CONTENT_MAX_LINES_RANGE.min), CONTENT_MAX_LINES_RANGE.max);
    },
    serialize: value => String(value),
  },
};

/**
 * 把后端返回的字符串键值表解析成完整 Settings，缺项按默认值补齐。
 * @param raw - 后端返回的持久化键值表
 * @returns 完整的应用设置快照
 */
export function parseSettings(raw: Record<string, string>): Settings {
  const entries = (Object.keys(SETTINGS_SCHEMA) as (keyof Settings)[]).map(key => {
    const definition = SETTINGS_SCHEMA[key];
    return [key, definition.parse(raw[definition.storageKey])];
  });
  return Object.fromEntries(entries) as Settings;
}

/**
 * 取设置项在后端持久化时使用的键名，避免各处硬编码字符串。
 * @param key - 设置项名称
 * @returns 对应的 snake_case 存储键
 */
export function settingStorageKey<K extends keyof Settings>(key: K): string {
  return SETTINGS_SCHEMA[key].storageKey;
}

/**
 * 按设置项自己的规则把值转成后端接受的字符串。
 * @param key - 设置项名称，决定使用哪条序列化规则
 * @param value - 待写入的设置值
 * @returns 可直接持久化的字符串
 */
export function serializeSetting<K extends keyof Settings>(key: K, value: Settings[K]): string {
  return SETTINGS_SCHEMA[key].serialize(value as never);
}
