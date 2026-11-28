// 领域端口：历史记录的导出与导入。
/** 历史记录备份仓储契约，封装系统文件选择与读写 */
export interface BackupRepository {
  /**
   * 导出全部历史；false 表示用户取消保存。
   * @returns 导出成功返回 true，用户取消或失败返回 false
   */
  export(): Promise<boolean>;
  /**
   * 导入历史；null 表示用户取消，数字为新增条数。
   * @returns 取消返回 null，成功返回新增条目数
   */
  import(): Promise<number | null>;
}
