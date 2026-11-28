// 把 GitHub Release 产物镜像到 Gitee Release（国内手动下载点）。
// 需要 env: GITEE_TOKEN / GITEE_OWNER / GITEE_REPO / TAG；产物目录默认 gitee-assets。
// 可选 env: TARGET_COMMITISH（tag 指向的 commit SHA，缺省用 main 分支名）。
//
// 做法参考 OplusKey-lsposed 的 tools/gitee-release.sh：先查后建、表单编码、
// target_commitish 必填、超时重试、按附件名判重。
import { readFile, readdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

import { enabledPlatforms, platformForInstaller } from './release-platforms.mjs';

const token = process.env.GITEE_TOKEN;
const owner = process.env.GITEE_OWNER;
const repo = process.env.GITEE_REPO;
const tag = process.env.TAG;
const target = process.env.TARGET_COMMITISH ?? 'main';
const assetDir = process.env.ASSET_DIR ?? 'gitee-assets';

if (!token || !owner || !repo || !tag) {
  console.error('[gitee] 缺少 GITEE_TOKEN / GITEE_OWNER / GITEE_REPO / TAG');
  process.exit(1);
}

const api = `https://gitee.com/api/v5/repos/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/releases`;

/** 请求超时：小请求 60s，上传整包 300s；只兜连接/5xx 类临时故障，重试 2 次 */
async function request(url, init = {}, timeoutMs = 60_000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  let lastError;
  for (let attempt = 0; attempt < 3; attempt += 1) {
    try {
      const response = await fetch(url, { ...init, signal: controller.signal });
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
        // 4xx 是业务错误（参数错/已存在），重试无意义，直接抛
        const error = new Error(`${init.method ?? 'GET'} -> ${response.status}: ${text}`);
        if (response.status < 500 && response.status !== 429) throw error;
        lastError = error;
        continue;
      }
      clearTimeout(timer);
      return data;
    } catch (error) {
      lastError = error;
      if (error.name === 'AbortError') break;
      if (attempt < 2) await new Promise(resolve => setTimeout(resolve, 3000));
    }
  }
  clearTimeout(timer);
  throw lastError ?? new Error('[gitee] 请求失败');
}

/** 表单参数：Gitee 对 application/x-www-form-urlencoded 支持最稳 */
function form(params) {
  const body = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined) body.append(key, String(value));
  }
  return {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body,
  };
}

/** 按 tag 查已有 Release；没有时 Gitee 返回 200 + 字面量 null（不是 404） */
async function findRelease() {
  const data = await request(`${api}/tags/${encodeURIComponent(tag)}?access_token=${encodeURIComponent(token)}`);
  return data && typeof data === 'object' && !Array.isArray(data) && data.id ? data : null;
}

/** 建或更新 Release，返回带 id 的对象 */
async function ensureRelease() {
  const name = `Raindrops ${tag}`;
  const body = `Windows installer for Raindrops ${tag}.`;
  const existing = await findRelease();
  if (existing) {
    // PATCH 必带 tag_name；target_commitish 也带上，避免删 tag 重打后仍指向旧提交
    const init = form({
      access_token: token,
      tag_name: tag,
      name,
      body,
      target_commitish: target,
    });
    init.method = 'PATCH';
    const data = await request(`${api}/${existing.id}?access_token=${encodeURIComponent(token)}`, init);
    console.log(`[gitee] 更新已有 Release ${tag} 正文（id ${existing.id}）`);
    if (!data?.id) return existing;
    return data;
  }

  // 创建：target_commitish 必填，否则 400 target_commitish is missing
  const data = await request(
    `${api}?access_token=${encodeURIComponent(token)}`,
    form({
      access_token: token,
      tag_name: tag,
      name,
      body,
      target_commitish: target,
    })
  );
  console.log(`[gitee] 已建 Release ${tag}（id ${data?.id}）`);
  return data;
}

/** 读取附件列表失败时降级为空（按名字判重失效，但上传仍可进行） */
async function listAttachmentNames(releaseId) {
  try {
    const data = await request(`${api}/${releaseId}/attach_files?access_token=${encodeURIComponent(token)}`);
    const items = Array.isArray(data) ? data : (data?.attach_files ?? []);
    return new Set(items.map(item => item.name));
  } catch (error) {
    console.warn(`[gitee] 读取附件列表失败，跳过去重: ${error.message}`);
    return new Set();
  }
}

/** 上传单个附件；「已存在」类错误视为幂等成功 */
async function uploadFile(releaseId, filePath, fileName) {
  const form = new FormData();
  form.append('access_token', token);
  form.append('file', new Blob([await readFile(filePath)]), fileName);
  try {
    return await request(
      `${api}/${releaseId}/attach_files?access_token=${encodeURIComponent(token)}`,
      { method: 'POST', body: form },
      300_000
    );
  } catch (error) {
    if (/exist|已存在|重复/i.test(error.message)) {
      console.warn(`[gitee] 附件已存在，跳过: ${fileName}`);
      return null;
    }
    throw error;
  }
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

// 按名字判重：已在 Gitee 上的附件跳过，避免删了又传
const existingNames = await listAttachmentNames(releaseId);

// 先传安装包与签名，拿到 Gitee 的真实下载地址后再改写并上传 latest.json
const uploadedUrls = new Map();
for (const name of files.filter(file => file !== latestFile)) {
  if (existingNames.has(name)) {
    console.log(`[gitee] 跳过（已存在）: ${name}`);
    continue;
  }
  console.log(`[gitee] 上传: ${name}`);
  const result = await uploadFile(releaseId, join(assetDir, name), name);
  const url = result?.browser_download_url ?? result?.download_url ?? null;
  if (url) uploadedUrls.set(name, url);
}

if (latestFile) {
  await rewriteLatest(installerByPlatform, uploadedUrls);
  if (existingNames.has(latestFile)) {
    console.log(`[gitee] 跳过（已存在）: ${latestFile}`);
  } else {
    console.log(`[gitee] 上传: ${latestFile}`);
    await uploadFile(releaseId, join(assetDir, latestFile), latestFile);
  }
}
console.log(`[gitee] 完成: https://gitee.com/${owner}/${repo}/releases/tag/${tag}`);
