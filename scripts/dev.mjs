// 非阻塞启动：拉起 tauri dev 后立即退出本脚本，应用进程独立存活。
// 之前的问题：spawn 的子进程未 detached，Node 主进程会一直等它退出，调用方就挂住了。
// 日志写入 .tauri-dev.log，用 `pnpm dev:log` 查看。
import { spawn } from 'node:child_process';
import { openSync, closeSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const logPath = resolve(process.cwd(), '.tauri-dev.log');
const pidPath = resolve(process.cwd(), '.tauri-dev.pid');
const logFd = openSync(logPath, 'w');

const child = spawn('pnpm', ['tauri', 'dev'], {
  cwd: process.cwd(),
  env: process.env,
  shell: true,
  detached: true,
  stdio: ['ignore', logFd, logFd],
});

writeFileSync(pidPath, String(child.pid));
child.unref();
closeSync(logFd);

console.log(`[raindrops] 应用已在后台启动，日志: ${logPath}`);
console.log('[raindrops] 查看日志: pnpm dev:log');
console.log('[raindrops] 停止应用: pnpm dev:stop');
