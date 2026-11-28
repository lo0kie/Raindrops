import type { LogLevel } from '@/domain/repository/log-repository';
import type { LogRepository } from '@/domain/repository/log-repository';

/** 前端日志用例集合 */
export interface LogUseCases {
  /**
   * 按指定级别写一条前端日志。
   * @param level - 日志级别
   * @param message - 日志正文
   * @returns 无返回
   */
  log(level: LogLevel, message: string): Promise<void>;
  /**
   * 以 info 级别写日志的快捷入口。
   * @param message - 日志正文
   * @returns 无返回
   */
  info(message: string): Promise<void>;
  /**
   * 以 warn 级别写日志的快捷入口。
   * @param message - 日志正文
   * @returns 无返回
   */
  warn(message: string): Promise<void>;
  /**
   * 以 error 级别写日志的快捷入口。
   * @param message - 日志正文
   * @returns 无返回
   */
  error(message: string): Promise<void>;
}

/**
 * 组装日志用例：统一日志出口，info/warn/error 固定级别后交给仓储。
 * @param repo - 日志写入仓储端口
 * @returns 可注入 UI 的日志用例集合
 */
export function createLogUseCases(repo: LogRepository): LogUseCases {
  return {
    log: (level, message) => repo.log(level, message),
    info: message => repo.log('info', message),
    warn: message => repo.log('warn', message),
    error: message => repo.log('error', message),
  };
}
