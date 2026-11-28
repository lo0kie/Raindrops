// Infrastructure：历史记录备份的 Tauri IPC 适配。
import { invoke } from '@tauri-apps/api/core';

import type { BackupRepository } from '@/domain/repository/backup-repository';

/**
 * 导出全部历史到用户选择的文件；false 表示用户取消。
 * @returns 导出成功返回 true，取消或失败返回 false
 */
export function exportHistory(): Promise<boolean> {
  return invoke<boolean>('export_history');
}

/**
 * 从用户选择的文件导入历史；null 表示用户取消，数字为新增条数。
 * @returns 取消返回 null，成功返回新增条目数
 */
export function importHistory(): Promise<number | null> {
  return invoke<number | null>('import_history');
}

/** Tauri 备份仓储：实现 domain BackupRepository */
export class TauriBackupRepository implements BackupRepository {
  /**
   * 委托 Rust 侧完成历史导出。
   * @returns 导出成功返回 true，取消返回 false
   */
  export(): Promise<boolean> {
    return exportHistory();
  }

  /**
   * 委托 Rust 侧完成历史导入。
   * @returns 取消返回 null，成功返回新增条目数
   */
  import(): Promise<number | null> {
    return importHistory();
  }
}
