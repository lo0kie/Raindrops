import type { MetricsHistory, MetricsSnapshot } from '@/domain/entity/metrics';
import type { MetricsRepository } from '@/domain/repository/metrics-repository';

/** 系统资源指标用例集合 */
export interface MetricsUseCases {
  /**
   * 立即采集一次资源快照。
   * @returns 当前时刻的资源快照
   */
  snapshot(): Promise<MetricsSnapshot>;
  /**
   * 查询历史曲线。
   * @param limit - 最多返回的采样点数，0 表示全部
   * @returns 含采样间隔与快照序列的历史响应
   */
  history(limit: number): Promise<MetricsHistory>;
}

/**
 * 组装指标用例：采集与查询都委托给仓储，UI 只消费结果。
 * @param repo - 指标仓储端口
 * @returns 可注入 UI 的指标用例集合
 */
export function createMetricsUseCases(repo: MetricsRepository): MetricsUseCases {
  return {
    snapshot: () => repo.snapshot(),
    history: limit => repo.history(limit),
  };
}
