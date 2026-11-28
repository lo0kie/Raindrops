import { invoke } from '@tauri-apps/api/core';

import type { MetricsHistory, MetricsSnapshot } from '@/domain/entity/metrics';
import type { MetricsRepository } from '@/domain/repository/metrics-repository';

/** Tauri 指标仓储：采集与历史查询命令由 Rust 侧实现 */
export class TauriMetricsRepository implements MetricsRepository {
  /**
   * 调用 Rust 命令立即采集一次快照。
   * @returns 当前时刻的资源快照
   */
  snapshot(): Promise<MetricsSnapshot> {
    return invoke<MetricsSnapshot>('get_system_metrics');
  }

  /**
   * 调用 Rust 命令读取后台采样历史。
   * @param limit - 最多返回的采样点数，0 表示全部
   * @returns 含采样间隔与快照序列的历史响应
   */
  history(limit: number): Promise<MetricsHistory> {
    return invoke<MetricsHistory>('get_metric_history', { limit });
  }
}
