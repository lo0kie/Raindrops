// 把 GitHub Release 产物镜像到 Gitee Release。
// 需要 env: GITEE_TOKEN / GITEE_OWNER / GITEE_REPO / TAG；产物目录默认 gitee-assets。
import { readFile, readdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

import { enabledPlatforms, platformForInstaller } from './release-platforms.mjs';

const token = process.env.GITEE_TOKEN;
const owner = process.env.GITEE_OWNER;
const repo = process.env.GITEE_REPO;
const tag = process.env.TAG;
const assetDir = process.env.ASSET_DIR ?? 'gitee-assets';

if (!token || !owner || !repo || !tag) {
  console.error('[gitee] 缺少 GITEE_TOKEN / GITEE_OWNER / GITEE_REPO / TAG');
  process.exit(1);
}

const api = `https://gitee.com/api/v5/repos/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}`;

function redact(url) {
  const parsed = new URL(url);
  if (parsed.searchParams.has('access_token')) parsed.searchParams.set('access_token', '***');
  return parsed.toString();
}

async function request(url, init) {
  const response = await fetch(url, init);
  const text = await response.text();
  let data = null;
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      data = text;
    }
  }
  if (!response.ok) {
    throw new Error(`${init?.method ?? 'GET'} ${redact(url)} -> ${response.status}: ${text}`);
  }
  return data;
}

/** 优先创建；已存在时按 tag 查找，保证重复运行不失败 */
async function ensureRelease() {
  try {
    return await request(`${api}/releases?access_token=${encodeURIComponent(token)}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        access_token: token,
        tag_name: tag,
        name: `Raindrops ${tag}`,
        body: `Windows installer for Raindrops ${tag}.`,
        prerelease: false,
      }),
    });
  } catch (error) {
    console.warn(`[gitee] 创建 Release 失败，尝试按 tag 查找: ${error.message}`);
  }
  try {
    return await request(`${api}/releases/tags/${encodeURIComponent(tag)}?access_token=${encodeURIComponent(token)}`);
  } catch (error) {
    console.warn(`[gitee] 按 tag 查找失败，改为遍历 Release 列表: ${error.message}`);
  }
  try {
    const releases = await request(`${api}/releases?access_token=${encodeURIComponent(token)}&per_page=100`);
    const found = Array.isArray(releases) ? releases.find(item => item.tag_name === tag) : null;
    if (found) return found;
  } catch (error) {
    console.warn(`[gitee] 遍历 Release 列表失败: ${error.message}`);
  }
  throw new Error(`找不到 Gitee Release（${tag}），请确认 Gitee 仓库已同步该 tag`);
}

async function listAttachments(releaseId) {
  try {
    const data = await request(`${api}/releases/${releaseId}/attach_files?access_token=${encodeURIComponent(token)}`);
    return Array.isArray(data) ? data : (data?.attach_files ?? []);
  } catch (error) {
    console.warn(`[gitee] 读取附件列表失败，跳过去重: ${error.message}`);
    return [];
  }
}

async function deleteAttachment(releaseId, attachmentId) {
  try {
    await request(
      `${api}/releases/${releaseId}/attach_files/${attachmentId}?access_token=${encodeURIComponent(token)}`,
      { method: 'DELETE' }
    );
  } catch (error) {
    console.warn(`[gitee] 删除旧附件失败，继续上传: ${error.message}`);
  }
}

async function uploadFile(releaseId, filePath, fileName) {
  const form = new FormData();
  form.append('access_token', token);
  form.append('file', new Blob([await readFile(filePath)]), fileName);
  return request(`${api}/releases/${releaseId}/attach_files?access_token=${encodeURIComponent(token)}`, {
    method: 'POST',
    body: form,
  });
}

/** 按平台注册表改写 latest.json 的下载地址；签名与镜像无关，保持不变 */
async function rewriteLatest(installerByPlatform, uploadedUrls) {
  const latestPath = join(assetDir, 'latest.json');
  let raw;
  try {
    raw = await readFile(latestPath, 'utf8');
  } catch {
    return;
  }
  const latest = JSON.parse(raw);
  const platforms = latest.platforms ?? {};

  for (const [platform, installer] of installerByPlatform) {
    if (!platforms[platform]) {
      console.warn(`[gitee] latest.json 缺少平台 ${platform}，跳过改写`);
      continue;
    }
    platforms[platform].url =
      uploadedUrls.get(installer) ??
      `https://gitee.com/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(installer)}`;
  }

  await writeFile(latestPath, `${JSON.stringify(latest, null, 2)}\n`);
}

const release = await ensureRelease();
const releaseId = release?.id;
if (!releaseId) throw new Error('Gitee Release 响应缺少 id');

const files = (await readdir(assetDir)).filter(
  name => name.endsWith('-setup.exe') || name.endsWith('.sig') || name === 'latest.json'
);
if (files.length === 0) throw new Error(`[gitee] ${assetDir} 中没有可上传的产物`);

// 按 release-platforms 注册表匹配各架构安装包；未注册/缺失都在上传前失败
const installerByPlatform = new Map();
for (const installer of files.filter(name => name.endsWith('-setup.exe'))) {
  const config = platformForInstaller(installer);
  if (!config) throw new Error(`[gitee] 安装包未在 release-platforms.mjs 注册: ${installer}`);
  installerByPlatform.set(config.platform, installer);
}
const missingPlatforms = enabledPlatforms().filter(item => !installerByPlatform.has(item.platform));
if (missingPlatforms.length > 0) {
  throw new Error(`[gitee] 缺少平台安装包: ${missingPlatforms.map(item => item.platform).join(', ')}`);
}

const latestFile = files.includes('latest.json') ? 'latest.json' : null;

const existing = await listAttachments(releaseId);
for (const attachment of existing) {
  if (!files.includes(attachment.name)) continue;
  console.log(`[gitee] 删除同名旧附件: ${attachment.name}`);
  await deleteAttachment(releaseId, attachment.id);
}

// 先传安装包与签名，拿到 Gitee 的真实下载地址后再改写并上传 latest.json
const uploadedUrls = new Map();
for (const name of files.filter(file => file !== latestFile)) {
  console.log(`[gitee] 上传: ${name}`);
  const result = await uploadFile(releaseId, join(assetDir, name), name);
  const url = result?.browser_download_url ?? result?.download_url ?? null;
  if (url) uploadedUrls.set(name, url);
}

if (latestFile) {
  await rewriteLatest(installerByPlatform, uploadedUrls);
  console.log(`[gitee] 上传: ${latestFile}`);
  await uploadFile(releaseId, join(assetDir, latestFile), latestFile);
}
console.log(`[gitee] 完成: https://gitee.com/${owner}/${repo}/releases/tag/${tag}`);
