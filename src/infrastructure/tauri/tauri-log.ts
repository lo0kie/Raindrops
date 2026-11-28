import { invoke } from '@tauri-apps/api/core';

import type { LogLevel, LogRepository } from '@/domain/repository/log-repository';

/** Tauri 日志仓储：日志通道自身失败时静默，避免错误上报再引发新的错误 */
export class TauriLogRepository implements LogRepository {
  /**
   * 把前端日志写入 Rust 侧日志文件；日志通道自身失败时静默。
   * @param level - 日志级别
   * @param message - 日志正文，最长截断到 2000 字符
   * @returns 无返回
   */
  async log(level: LogLevel, message: string): Promise<void> {
    try {
      await invoke('log_frontend_error', { level, message: message.slice(0, 2000) });
    } catch {
      // 日志不可用时不再递归上报
    }
  }
}
