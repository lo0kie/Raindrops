// 前端日志端口：把关键异常写进 Rust 侧同一份日志文件。
/**
 * 日志级别：
 * - debug：调试信息。
 * - info：一般运行信息。
 * - warn：警告。
 * - error：错误与异常。
 */
export type LogLevel = 'debug' | 'info' | 'warn' | 'error';

/** 日志写入端口 */
export interface LogRepository {
  /**
   * 把前端日志写入 Rust 侧同一份日志文件。
   * @param level - 日志级别，决定记录前缀与过滤口径
   * @param message - 已格式化的日志正文
   * @returns 无返回
   */
  log(level: LogLevel, message: string): Promise<void>;
}
