// 停止后台应用：先按 pid 杀进程树，再按进程名兜底清理孙进程。
// 原因：detached 启动的 shell 可能先退出，pid 失效但 raindrops.exe 仍存活。
import { readFileSync, unlinkSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { execSync } from 'node:child_process';

const pidPath = resolve(process.cwd(), '.tauri-dev.pid');

// 1. 按 pid 杀进程树
if (existsSync(pidPath)) {
  const pid = Number(readFileSync(pidPath, 'utf8').trim());
  try {
    execSync(`taskkill /PID ${pid} /T /F`, { stdio: 'ignore' });
    console.log(`[raindrops] 已停止进程树（PID ${pid}）`);
  } catch {
    console.log(`[raindrops] 进程 ${pid} 已不存在`);
  }
  unlinkSync(pidPath);
}

// 2. 兜底：按进程名清理残留的 raindrops.exe / cargo build
try {
  execSync('taskkill /IM raindrops.exe /F', { stdio: 'ignore' });
  console.log('[raindrops] 已清理残留的 raindrops.exe');
} catch {
  // 没有残留进程时忽略
}

// 3. 清理占用 1420 的开发服务器
try {
  const out = execSync('netstat -ano | findstr ":1420" | findstr LISTENING', {
    encoding: 'utf8',
  });
  const pids = new Set(
    out
      .split('\n')
      .map(line => line.trim().split(/\s+/).at(-1))
      .filter(value => Boolean(value && value !== '0'))
  );
  for (const pid of pids) {
    try {
      execSync(`taskkill /PID ${pid} /T /F`, { stdio: 'ignore' });
      console.log(`[raindrops] 已释放 1420 端口（PID ${pid}）`);
    } catch {
      // 忽略已退出的进程
    }
  }
} catch {
  // 端口空闲时忽略
}

console.log('[raindrops] 已停止');
