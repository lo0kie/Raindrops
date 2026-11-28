// Infrastructure：Windows 系统集成的 Tauri IPC 适配。
import { invoke } from '@tauri-apps/api/core';

import type { SystemRepository } from '@/domain/repository/system-repository';

/** Tauri 系统集成仓储：把 IPC 命令映射为领域端口 */
export class TauriSystemRepository implements SystemRepository {
  isElevated(): Promise<boolean> {
    return invoke<boolean>('is_elevated');
  }

  restartAsAdmin(): Promise<void> {
    return invoke<void>('restart_as_admin');
  }

  isWinVOptimized(): Promise<boolean> {
    return invoke<boolean>('is_win_v_optimized');
  }

  setWinVOptimized(enable: boolean): Promise<boolean> {
    return invoke<boolean>('set_win_v_optimized', { enable });
  }

  restartExplorer(): Promise<void> {
    return invoke<void>('restart_explorer');
  }

  isElevatedAutostartEnabled(): Promise<boolean> {
    return invoke<boolean>('is_elevated_autostart_enabled');
  }

  setElevatedAutostart(enable: boolean): Promise<void> {
    return invoke<void>('set_elevated_autostart', { enable });
  }
}
