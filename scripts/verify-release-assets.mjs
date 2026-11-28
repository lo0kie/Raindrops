// 只校验当前启用的发布平台，避免多架构时漏传某个安装包/签名。
// 用法：node scripts/verify-release-assets.mjs release.json
import { readFile } from 'node:fs/promises';

import { enabledPlatforms } from './release-platforms.mjs';

const file = process.argv[2] ?? 'release.json';
const release = JSON.parse(await readFile(file, 'utf8'));

if (release.isDraft || release.isPrerelease) {
  console.error('release is not public latest:', release);
  process.exit(1);
}

const names = new Set((release.assets ?? []).map(asset => asset.name));
const missing = [];

if (!names.has('latest.json')) missing.push('latest.json');

for (const item of enabledPlatforms()) {
  const installer = [...names].find(name => name.endsWith(item.installerSuffix));
  if (!installer) {
    missing.push(`${item.platform} installer (${item.installerSuffix})`);
    continue;
  }
  if (!names.has(`${installer}.sig`)) {
    missing.push(`${installer}.sig`);
  }
}

if (missing.length > 0) {
  console.error('missing release assets:', missing, [...names]);
  process.exit(1);
}

console.log('published:', release.tagName, release.url, 'assets:', [...names].join(','));
