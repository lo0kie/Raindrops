// 前端统一异常出口：日志级别与生产/开发策略见 logger。
import { logError } from '@/presentation/logger';

/** 统一异常文本格式化，供 UI 层直接复用 */
export { formatError } from '@/presentation/logger';

/**
 * 记录异常；日志通道失败时静默，避免递归。
 * @param context - 出错场景标识，用于日志定位
 * @param error - 原始异常对象或文本
 * @returns 无返回值
 */
export function reportError(context: string, error: unknown): void {
  logError(context, error);
}
