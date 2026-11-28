// 版本号统一升级：以 package.json 为入口，同步 Cargo.toml / Cargo.lock / tauri.conf.json。
// 用法：
//   pnpm version:bump patch|minor|major
//   pnpm version:bump 0.2.0
//   pnpm version:bump 0.2.0 --dry-run
import { readFile, writeFile } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const files = {
  package: 'package.json',
  tauri: 'src-tauri/tauri.conf.json',
  cargo: 'src-tauri/Cargo.toml',
  lock: 'src-tauri/Cargo.lock',
};

const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;

function fail(message) {
  console.error(`\n[version:bump] ${message}\n`);
  process.exit(1);
}

const args = process.argv.slice(2);
const dryRun = args.includes('--dry-run');
const input = args.find(arg => !arg.startsWith('--'));
if (!input) fail('缺少目标版本：patch | minor | major | x.y.z');

// 从一致的版本状态出发，避免把已有的不一致悄悄传播到新版本
const preCheck = spawnSync(process.execPath, [resolve(root, 'scripts/check-version.mjs')], { stdio: 'inherit' });
if (preCheck.status !== 0) fail('当前版本号不一致，请先手动统一后再 bump');

const packagePath = resolve(root, files.package);
const pkg = JSON.parse(await readFile(packagePath, 'utf8'));
const current = pkg.version;
const currentMatch = SEMVER.exec(current);
if (!currentMatch) fail(`package.json 当前版本不是合法 SemVer: ${current}`);

let next;
if (['patch', 'minor', 'major'].includes(input)) {
  if (currentMatch[4]) fail(`当前是预发布版本 ${current}，请显式传入目标版本`);
  let [major, minor, patch] = current.split('.').map(Number);
  if (input === 'major') {
    major += 1;
    minor = 0;
    patch = 0;
  } else if (input === 'minor') {
    minor += 1;
    patch = 0;
  } else {
    patch += 1;
  }
  next = `${major}.${minor}.${patch}`;
} else {
  next = input.replace(/^v/, '');
  if (!SEMVER.test(next)) fail(`目标版本不是合法 SemVer: ${input}`);
}

if (next === current) fail(`目标版本与当前版本相同: ${current}`);

// 先全部算出新内容，确认四处都能替换后再统一写入，避免改到一半失败
const packageContent = `${JSON.stringify({ ...pkg, version: next }, null, 2)}\n`;

const tauriPath = resolve(root, files.tauri);
const tauri = JSON.parse(await readFile(tauriPath, 'utf8'));
if (typeof tauri.version !== 'string' || !SEMVER.test(tauri.version)) {
  fail(`tauri.conf.json 的 version 不是字面量 SemVer（当前 ${tauri.version}），请先改回字面量`);
}
const tauriContent = `${JSON.stringify({ ...tauri, version: next }, null, 2)}\n`;

const cargoPath = resolve(root, files.cargo);
const cargo = await readFile(cargoPath, 'utf8');
const cargoContent = cargo.replace(/(\[package\][\s\S]*?\nversion\s*=\s*")[^"]+(")/, `$1${next}$2`);
if (cargoContent === cargo) fail('Cargo.toml 的 [package] 段中找不到 version');

const lockPath = resolve(root, files.lock);
const lock = await readFile(lockPath, 'utf8');
const lockContent = lock.replace(/(name = "raindrops"\r?\nversion = ")[^"]+(")/, `$1${next}$2`);
if (lockContent === lock) fail('Cargo.lock 中找不到 raindrops 的版本号');

console.log(`[version:bump] ${current} -> ${next}${dryRun ? '（dry-run，不写入）' : ''}`);

if (!dryRun) {
  await Promise.all([
    writeFile(packagePath, packageContent),
    writeFile(tauriPath, tauriContent),
    writeFile(cargoPath, cargoContent),
    writeFile(lockPath, lockContent),
  ]);

  const check = spawnSync(process.execPath, [resolve(root, 'scripts/check-version.mjs')], { stdio: 'inherit' });
  if (check.status !== 0) fail('版本校验失败，请检查后重新执行');
}

console.log(`[version:bump] ${dryRun ? '将同步' : '已同步'}：${Object.values(files).join(', ')}`);
console.log('[version:bump] 下一步：');
console.log(`  git add ${Object.values(files).join(' ')}`);
console.log(`  git commit -m "chore(release): v${next}"`);
console.log(`  git tag v${next}`);
console.log(`  git push origin main --tags`);
