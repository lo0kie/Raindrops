// 快速打包：用 debug profile 生成安装包，本地验证用，比 release（fat LTO）快 3–4 倍。
// 自动从 .tauri/ 读取 updater 签名私钥注入环境变量，密钥内容不会打印到日志。
// 正式发布仍走 pnpm tauri build（release profile，体积更小）。
import { spawnSync } from 'node:child_process';
import { readFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const keyPath = path.join(root, '.tauri', 'raindrops.key');
const passwordPath = path.join(root, '.tauri', 'updater-key-password.txt');

const env = { ...process.env };
if (existsSync(keyPath) && existsSync(passwordPath)) {
  env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(keyPath, 'utf8');
  env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = readFileSync(passwordPath, 'utf8').replace(/[\r\n]/g, '');
} else {
  console.warn('[package:fast] 未找到签名密钥，将只生成安装包（无 updater 签名产物）');
}

const result = spawnSync('pnpm', ['tauri', 'build', '--debug', ...process.argv.slice(2)], {
  cwd: root,
  env,
  stdio: 'inherit',
  shell: process.platform === 'win32',
});
process.exit(result.status ?? 1);
