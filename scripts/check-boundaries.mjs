// 轻量分层边界检查：不引入额外依赖，扫描 import 说明符。
// 规则与各层 README 保持一致；发现越界时 exit 1。
import { readdir, readFile } from 'node:fs/promises';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const rootPath = fileURLToPath(new URL('../src/', import.meta.url));

const rules = {
  domain: [
    ['@/application', 'domain 不能依赖 application'],
    ['@/infrastructure', 'domain 不能依赖 infrastructure'],
    ['@/presentation', 'domain 不能依赖 presentation'],
    ['@/composition', 'domain 不能依赖 composition'],
    ['vue', 'domain 不能依赖 Vue'],
    ['@tauri-apps', 'domain 不能依赖 Tauri'],
  ],
  application: [
    ['@/infrastructure', 'application 不能依赖 infrastructure'],
    ['@/presentation', 'application 不能依赖 presentation'],
    ['@/composition', 'application 不能依赖 composition'],
    ['@tauri-apps', 'application 不能依赖 Tauri'],
  ],
  presentation: [
    ['@/infrastructure', 'presentation 不能直接依赖 infrastructure'],
    ['@tauri-apps', 'presentation 不能直接依赖 Tauri SDK'],
    ['@/application/bootstrap', '组合根已移到 @/composition/bootstrap'],
  ],
  infrastructure: [
    ['@/presentation', 'infrastructure 不能依赖 presentation'],
    ['@/composition', 'infrastructure 不能依赖 composition'],
  ],
};

const files = [];
async function walk(dir) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) await walk(path);
    else if (/\.(ts|vue)$/.test(entry.name)) files.push(path);
  }
}
await walk(rootPath);

let failed = false;
for (const file of files) {
  const rel = relative(rootPath, file).replaceAll('\\', '/');
  const layer = rel.split('/')[0];
  const forbidden = rules[layer];
  if (!forbidden) continue;

  const source = await readFile(file, 'utf8');
  for (const match of source.matchAll(/(?:from\s+|import\s*\()["']([^"']+)["']/g)) {
    const spec = match[1];
    const hit = forbidden.find(([prefix]) => spec === prefix || spec.startsWith(`${prefix}/`));
    if (hit) {
      failed = true;
      console.error(`${rel}: 禁止导入 ${spec} —— ${hit[1]}`);
    }
  }
}

// Rust 侧同样检查 crate:: 路径，避免分层规则只靠人读
const rustRoot = fileURLToPath(new URL('../src-tauri/src/', import.meta.url));
const rustRules = {
  domain: ['crate::application', 'crate::infrastructure', 'crate::presentation'],
  application: ['crate::infrastructure', 'crate::presentation'],
  presentation: ['crate::infrastructure'],
  infrastructure: ['crate::presentation'],
};
const rustFiles = [];
async function walkRust(dir) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) await walkRust(path);
    else if (entry.name.endsWith('.rs')) rustFiles.push(path);
  }
}
await walkRust(rustRoot);

for (const file of rustFiles) {
  const rel = relative(rustRoot, file).replaceAll('\\', '/');
  const layer = rel.split('/')[0];
  const forbidden = rustRules[layer];
  if (!forbidden) continue;
  const source = await readFile(file, 'utf8');
  for (const line of source.split('\n')) {
    if (!line.trimStart().startsWith('use ')) continue;
    const hit = forbidden.find(prefix => line.includes(prefix));
    if (hit) {
      failed = true;
      console.error(`src-tauri/src/${rel}: 禁止 ${hit}`);
    }
  }
}

if (failed) {
  process.exitCode = 1;
} else {
  console.log(`boundary check passed (${files.length} ts/vue, ${rustFiles.length} rs)`);
}
