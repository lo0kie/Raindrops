// 前端统一日志出口。
// 开发期 debug/info 全量输出到控制台并写入 Rust 日志文件；
// 生产只保留 warn/error，调试日志直接剪枝，不产生输出也不落盘。
/* eslint-disable no-console -- 统一日志出口，开发期刻意输出到控制台 */
import { logUseCases } from '@/composition/bootstrap';
import type { LogLevel } from '@/domain/repository/log-repository';

/** 是否开发构建，决定调试日志是否输出与落盘 */
const isDev = import.meta.env.DEV;
/** 单条日志的最大字符数，超出部分截断 */
const MAX_LENGTH = 2000;

/**
 * 把任意异常归一成可读文本：Error 取类型与消息，对象走 JSON 兜底。
 * @param error - 待格式化的异常值
 * @returns 可读的错误描述文本
 */
export function formatError(error: unknown): string {
  if (error instanceof Error) return `${error.name}: ${error.message}`;
  if (typeof error === 'string') return error;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

/**
 * 把日志附带细节转成文本，字符串直接使用，其余走异常格式化。
 * @param detail - 日志附带的原始细节
 * @returns 可直接拼进日志消息的文本
 */
function describe(detail: unknown): string {
  return typeof detail === 'string' ? detail : formatError(detail);
}

/**
 * 按级别输出到控制台（仅开发期）并按需写入 Rust 日志文件。
 * @param level - 日志级别
 * @param context - 场景标识，作为消息前缀
 * @param detail - 可选的附带细节，会格式化后追加到消息
 * @returns 无返回值
 */
function emit(level: LogLevel, context: string, detail?: unknown): void {
  const message = (detail === undefined ? context : `${context}: ${describe(detail)}`).slice(0, MAX_LENGTH);
  if (isDev)
    if (level === 'error') console.error(`[raindrops] ${message}`);
    else if (level === 'warn') console.warn(`[raindrops] ${message}`);
    else if (level === 'info') console.info(`[raindrops] ${message}`);
    else console.debug(`[raindrops] ${message}`);
  // 开发期全量落盘便于回溯；生产只把 warn/error 写进 Rust 日志
  if (isDev || level === 'warn' || level === 'error') void logUseCases.log(level, message);
}

/**
 * 开发期流程细节；生产环境完全剪枝。
 * @param context - 场景标识
 * @param detail - 可选的附带细节
 * @returns 无返回值
 */
export function logDebug(context: string, detail?: unknown): void {
  if (isDev) emit('debug', context, detail);
}

/**
 * 开发期生命周期节点；生产环境完全剪枝。
 * @param context - 场景标识
 * @param detail - 可选的附带细节
 * @returns 无返回值
 */
export function logInfo(context: string, detail?: unknown): void {
  if (isDev) emit('info', context, detail);
}

/**
 * 可恢复的异常：开发控制台 + 生产日志文件。
 * @param context - 场景标识
 * @param detail - 可选的附带细节
 * @returns 无返回值
 */
export function logWarn(context: string, detail?: unknown): void {
  emit('warn', context, detail);
}

/**
 * 未预期异常：任何环境都记录。
 * @param context - 场景标识
 * @param error - 原始异常对象或文本
 * @returns 无返回值
 */
export function logError(context: string, error: unknown): void {
  emit('error', context, error);
}
