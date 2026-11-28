// 应用层用例：历史备份，只依赖 domain 端口。
import type { BackupRepository } from '@/domain/repository/backup-repository';

/** 历史备份用例集合 */
export interface BackupUseCases {
  /**
   * 导出全部历史；false 表示用户取消了保存对话框。
   * @returns 导出成功返回 true，取消或失败返回 false
   */
  export(): Promise<boolean>;
  /**
   * 导入历史文件；null 表示用户取消，数字为新增条数。
   * @returns 取消返回 null，成功返回新增条目数
   */
  import(): Promise<number | null>;
}

/**
 * 组装备份用例：把导出/导入请求原样交给仓储，用例层不碰文件 IO。
 * @param repo - 历史备份仓储端口
 * @returns 可注入 UI 的备份用例集合
 */
export function createBackupUseCases(repo: BackupRepository): BackupUseCases {
  return {
    export: () => repo.export(),
    import: () => repo.import(),
  };
}
