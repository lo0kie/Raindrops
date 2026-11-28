// 设置契约的 TS 视图：键名、默认值与合法范围全部来自 shared/settings.json。
// 新增设置时先改契约文件，再补 Rust 的校验规则与界面文案，避免两端各写一份。
import layoutsRaw from '../../../shared/layouts.json' with { type: 'json' };
import raw from '../../../shared/settings.json' with { type: 'json' };

/** 设置契约条目：定义持久化键、默认值与合法范围 */
export interface SettingContract {
  /** 持久化键（snake_case），Rust 侧 keys 与之一一对应 */
  key: string;
  /** 默认值：字符串 / 数字 / 布尔 */
  default: string | number | boolean;
  /** 数值型设置的下界，可省略 */
  min?: number;
  /** 数值型设置的上界，可省略 */
  max?: number;
  /** 枚举型设置的合法取值 */
  values?: readonly string[];
}

/** 契约条目表：按设置项 id（camelCase）索引 */
export const SETTINGS_CONTRACT = raw.settings as unknown as Record<string, SettingContract>;

/**
 * 取设置项的持久化键；契约缺项时直接报错，避免静默写入错误 key。
 * @param id - 设置项 id（camelCase），对应 SETTINGS_CONTRACT 的索引键
 * @returns 契约中声明的 snake_case 持久化键
 */
export function contractKey(id: string): string {
  const entry = SETTINGS_CONTRACT[id];
  if (!entry) throw new Error(`设置契约缺少 ${id}`);
  return entry.key;
}

/**
 * 取设置项默认值，由调用方指定目标类型。
 * @param id - 设置项 id（camelCase）
 * @returns 契约中声明的默认值，按 T 断言
 */
export function contractDefault<T>(id: string): T {
  const entry = SETTINGS_CONTRACT[id];
  if (!entry) throw new Error(`设置契约缺少 ${id}`);
  return entry.default as T;
}

/** 排版预设条目：与 shared/layouts.json 一一对应 */
export interface LayoutContract {
  id: string;
  labelKey: string;
  fontSize: number;
  cornerRadius: number;
  listGap: number;
  listPadding: number;
  compactList: boolean;
  contentMaxLines: number;
  fontFamily: string;
}

/** shared/layouts.json 的原始结构 */
interface LayoutFileContract {
  version: number;
  defaultLayout: string;
  layouts: LayoutContract[];
}

const layoutFile = layoutsRaw as LayoutFileContract;
if (layoutFile.version !== 1) throw new Error(`layouts.json 版本不支持: ${layoutFile.version}`);
if (layoutFile.layouts.length === 0) throw new Error('layouts.json 至少需要一个排版预设');

/** 全部排版预设 */
export const LAYOUT_CONTRACTS: readonly LayoutContract[] = layoutFile.layouts;

/** 默认排版预设；id 未命中时回退第一套 */
export const DEFAULT_LAYOUT_CONTRACT =
  LAYOUT_CONTRACTS.find(layout => layout.id === layoutFile.defaultLayout) ?? LAYOUT_CONTRACTS[0]!;

/**
 * 取数值型设置的范围；缺省为 0，调用方应保证契约里声明了 min/max。
 * @param id - 设置项 id（camelCase）
 * @returns 含 min / max 的合法区间对象
 */
export function contractRange(id: string): { min: number; max: number } {
  const entry = SETTINGS_CONTRACT[id];
  return { min: entry?.min ?? 0, max: entry?.max ?? 0 };
}
