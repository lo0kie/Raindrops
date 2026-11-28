// 校验三处版本号一致：package.json / Cargo.toml / tauri.conf.json（以及 Cargo.lock）。
// 可选传入 tag（如 v0.1.0），额外校验 tag 与版本号一致。
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

function read(relativePath) {
  return readFileSync(resolve(root, relativePath), 'utf8');
}

function fail(message) {
  console.error(`\n[version] ${message}\n`);
  process.exit(1);
}

const pkgVersion = JSON.parse(read('package.json')).version;
const tauriVersion = JSON.parse(read('src-tauri/tauri.conf.json')).version;

const cargoToml = read('src-tauri/Cargo.toml');
const packageSection = cargoToml.split('[package]')[1]?.split(/^\[/m)[0] ?? '';
const cargoVersion = packageSection.match(/^version\s*=\s*"([^"]+)"/m)?.[1];

const cargoLock = read('src-tauri/Cargo.lock');
const lockVersion = cargoLock.match(/name = "raindrops"\r?\nversion = "([^"]+)"/)?.[1];

const versions = {
  'package.json': pkgVersion,
  'Cargo.toml': cargoVersion,
  'Cargo.lock': lockVersion,
  'tauri.conf.json': tauriVersion,
};

console.log('[version] 版本号：');
for (const [file, version] of Object.entries(versions)) {
  console.log(`  ${file.padEnd(18)} ${version ?? '<missing>'}`);
}

for (const [file, version] of Object.entries(versions)) {
  if (!version) fail(`${file} 中找不到版本号`);
  if (version !== pkgVersion) {
    fail(`${file} 的版本 ${version} 与 package.json 的 ${pkgVersion} 不一致`);
  }
}

const tag = process.argv[2]?.replace(/^refs\/tags\//, '');
if (tag) {
  const tagVersion = tag.replace(/^v/, '');
  if (tagVersion !== pkgVersion) {
    fail(`tag ${tag} 与版本号 ${pkgVersion} 不一致，请先统一版本再打 tag`);
  }
  console.log(`[version] tag ${tag} 校验通过`);
}

console.log('[version] 全部一致');
