/**
 * 字体名拼音混排（零运行时依赖）：移植 FretLogic 的拼音分组逻辑。
 *
 * 复用浏览器内置 Intl.Collator('zh-Hans-CN') 的拼音序，通过 23 个拼音首字母的
 * CJK 边界锚点反查分组键；个别 ICU 与词库不一致的字由生成表修正。
 * 同组内拉丁字母在前、汉字按拼音在后，字母开头的字体不会沉到列表底部。
 */
import rawPinyinOverrides from './pinyin-overrides.json' with { type: 'json' };

/** 拼音分组例外表（生成物，见 scripts/generate-pinyin-overrides.mjs，勿手改） */
const PINYIN_OVERRIDES = rawPinyinOverrides as Readonly<Record<string, string>>;

const collator = new Intl.Collator('zh-Hans-CN', { sensitivity: 'variant' });

/**
 * 拼音首字母边界锚点（无 I/U/V：普通话无对应音节声母）。
 * 每个锚点取该字母拼音序最靠前的常用字，collator 顺序即拼音序，故已按 A→Z 升序。
 * 运行时与生成脚本共用本数组及 pinyinIcuGroupKey，避免两处算法分叉。
 */
const PINYIN_BOUNDARIES: readonly (readonly [string, string])[] = [
  ['A', '阿'],
  ['B', '八'],
  ['C', '擦'],
  ['D', '搭'],
  ['E', '额'],
  ['F', '发'],
  ['G', '噶'],
  ['H', '哈'],
  ['J', '击'],
  ['K', '喀'],
  ['L', '垃'],
  ['M', '妈'],
  ['N', '拿'],
  ['O', '哦'],
  ['P', '趴'],
  ['Q', '七'],
  ['R', '然'],
  ['S', '撒'],
  ['T', '塌'],
  ['W', '挖'],
  ['X', '昔'],
  ['Y', '呀'],
  ['Z', '匝'],
];

/**
 * 按 ICU 拼音序把单个汉字归到 A-Z 分组键：取最后一个不大于该字的锚点。
 * @param ch - 单个汉字
 * @returns 该汉字所属的拼音首字母
 */
export const pinyinIcuGroupKey = (ch: string): string => {
  let [previous] = PINYIN_BOUNDARIES[0]!;
  for (const [letter, anchor] of PINYIN_BOUNDARIES) {
    if (collator.compare(ch, anchor) < 0) break;
    previous = letter;
  }
  return previous;
};

const ASCII_LETTER_RE = /^[a-zA-Z]$/;
const CJK_RE = /^[\u4e00-\u9fff]$/;
const DIGIT_RE = /^[0-9]$/;
const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
/** 字体名元信息记忆上限；正常字体列表远低于此值 */
const MEMO_LIMIT = 4096;

/** 字体名派生元信息：分组键与书写类别都只由首字符决定 */
interface FontNameMeta {
  /** A-Z 或 # */
  groupKey: string;
  /** 0 拉丁字母、1 汉字、2 其他 */
  scriptClass: number;
}

const metaMemo = new Map<string, FontNameMeta>();

/**
 * 计算并缓存字体名的首字符元信息。
 * @param name - 字体名
 * @returns 分组键与书写类别
 */
const getNameMeta = (name: string): FontNameMeta => {
  const memo = metaMemo.get(name);
  if (memo) return memo;

  const ch = name.trim().charAt(0);
  let groupKey: string;
  if (!ch) groupKey = '#';
  else if (PINYIN_OVERRIDES[ch]) groupKey = PINYIN_OVERRIDES[ch]!;
  else if (ASCII_LETTER_RE.test(ch)) groupKey = ch.toUpperCase();
  else if (DIGIT_RE.test(ch) || !CJK_RE.test(ch)) groupKey = '#';
  else groupKey = pinyinIcuGroupKey(ch);

  const meta: FontNameMeta = {
    groupKey,
    scriptClass: ASCII_LETTER_RE.test(ch) ? 0 : CJK_RE.test(ch) ? 1 : 2,
  };
  if (metaMemo.size >= MEMO_LIMIT) metaMemo.clear();
  metaMemo.set(name, meta);
  return meta;
};

/**
 * 分组键展示顺序：A-Z → 0..25；# 置末。
 * @param key - 分组键
 * @returns 排序权重
 */
const groupOrder = (key: string): number => {
  const index = ALPHABET.indexOf(key);
  return index === -1 ? ALPHABET.length : index;
};

/**
 * 字体名混排比较器（三级）：
 * 1) 先按 A-Z 分组序，数字/符号置末；
 * 2) 同组内拉丁字母在前、汉字在后；
 * 3) 同类内按 collator 的字母序 / 拼音序升序。
 * @param a - 字体名 A
 * @param b - 字体名 B
 * @returns 负数表示 A 在前，正数表示 B 在前
 */
export const compareFontNames = (a: string, b: string): number => {
  const metaA = getNameMeta(a);
  const metaB = getNameMeta(b);
  const orderA = groupOrder(metaA.groupKey);
  const orderB = groupOrder(metaB.groupKey);
  if (orderA !== orderB) return orderA - orderB;
  if (metaA.scriptClass !== metaB.scriptClass) return metaA.scriptClass - metaB.scriptClass;
  return collator.compare(a, b);
};
