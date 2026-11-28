//! 系统资源指标用例：只做编排，采集细节由注入的端口实现。

use crate::application::service::AppState;
use crate::domain::metrics::{MetricsHistory, MetricsSnapshot};

/// 立即采集一次资源快照。
///
/// # 参数
/// - `state`: 应用共享状态，提供指标端口
///
/// # 返回
/// 当前时刻的快照；平台不支持的字段为 None。
pub fn get_system_metrics(state: &AppState) -> MetricsSnapshot {
    state.metrics.sample()
}

/// 查询已保留的历史曲线。
///
/// # 参数
/// - `state`: 应用共享状态，提供指标端口
/// - `limit`: 最多返回的采样点数，0 表示全部
///
/// # 返回
/// 含采样间隔与快照序列的历史响应。
pub fn get_metric_history(state: &AppState, limit: usize) -> MetricsHistory {
    state.metrics.history(limit)
}
