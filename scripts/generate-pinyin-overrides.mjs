/**
 * 生成字体拼音分组例外表（src/presentation/utils/pinyin-overrides.json）。
 *
 * 运行时 font-sort.ts 不引入任何拼音库，只用 Intl.Collator('zh-Hans-CN') 加边界锚点
 * 反查首字母；ICU 与 pinyin-pro 词库有个别出入，本脚本在 U+4E00–U+9FFF 上逐字比对，
 * 把不一致的字固化成覆盖表。pinyin-pro 仅作为开发依赖，不进入生产包。
 *
 * 用法：pnpm gen:pinyin
 * 注意：结果依赖当前 Node 的 ICU 数据与 pinyin-pro 版本，升级后重新生成并 review diff。
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { pinyin } from 'pinyin-pro';

// 直接复用运行时算法，保证生成时与运行时算出的分组键一致
import { pinyinIcuGroupKey } from '../src/presentation/utils/font-sort.ts';

const here = dirname(fileURLToPath(import.meta.url));
const out = resolve(here, '../src/presentation/utils/pinyin-overrides.json');

/** 分组键不一致的汉字 → pinyin-pro 首字母 */
const overrides = {};
for (let code = 0x4e00; code <= 0x9fff; code += 1) {
  const ch = String.fromCodePoint(code);
  // pinyin() 的返回类型随 options 变化，这里只关心单字母
  const letter = pinyin(ch, { pattern: 'first', toneType: 'none' });
  if (typeof letter !== 'string' || !/^[A-Za-z]$/.test(letter)) continue;
  const proKey = letter.toUpperCase();
  if (pinyinIcuGroupKey(ch) !== proKey) overrides[ch] = proKey;
}

// 按码点升序输出，保证生成结果稳定可 diff
const sorted = {};
for (const key of Object.keys(overrides).sort()) sorted[key] = overrides[key];

mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, `${JSON.stringify(sorted, null, 2)}\n`, 'utf-8');
console.log(`[pinyin-overrides] 共 ${Object.keys(sorted).length} 条不一致 → ${out}`);
