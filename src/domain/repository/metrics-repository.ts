import type { MetricsHistory, MetricsSnapshot } from '@/domain/entity/metrics';

// 领域端口：系统资源指标采集与历史查询
/** 系统资源指标仓储端口 */
export interface MetricsRepository {
  /**
   * 立即采集一次资源快照（不写入历史曲线）。
   * @returns 当前时刻的资源快照
   */
  snapshot(): Promise<MetricsSnapshot>;
  /**
   * 查询后台定时采样保留的历史曲线。
   * @param limit - 最多返回的采样点数，0 表示全部
   * @returns 含采样间隔与快照序列的历史响应
   */
  history(limit: number): Promise<MetricsHistory>;
}
