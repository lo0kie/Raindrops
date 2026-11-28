//! 指标实体：一次系统资源快照与可查询的历史曲线。
//! 纯数据结构，不依赖 IO；采集由 infrastructure 实现，前端按同名 camelCase 字段消费。

use serde::Serialize;

/// 单次系统资源快照：进程与系统两条线 + 应用数据占用。
/// 各容量字段统一用字节，百分比用 0–100 的浮点，采集不到的项用 None。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSnapshot {
    /// 采样时刻的 Unix 毫秒时间戳
    pub timestamp: i64,
    /// 进程常驻内存（RSS，字节）
    pub process_rss_bytes: Option<u64>,
    /// 系统物理内存总量（字节）
    pub system_total_bytes: Option<u64>,
    /// 系统当前可用物理内存（字节）
    pub system_available_bytes: Option<u64>,
    /// 系统内存已用百分比（0–100）
    pub system_used_percent: Option<f64>,
    /// 数据目录所在磁盘总容量（字节）
    pub disk_total_bytes: Option<u64>,
    /// 数据目录所在磁盘可用空间（字节）
    pub disk_available_bytes: Option<u64>,
    /// 应用数据目录占用（字节，数据库 + 图片缓存等）
    pub app_data_bytes: Option<u64>,
    /// 数据库文件字节数
    pub database_bytes: Option<u64>,
    /// 进程自启动以来的 CPU 使用时间（秒）
    pub process_cpu_seconds: Option<f64>,
    /// 进程自启动以来的运行时间（秒）
    pub uptime_seconds: u64,
}

/// 历史曲线查询的响应：采样间隔 + 快照序列，前端按时间戳直接画折线。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsHistory {
    /// 相邻两次采样的目标间隔（秒）
    pub interval_seconds: u64,
    /// 当前保留的采样点数（最多为容量上限）
    pub retained: usize,
    /// 按时间升序排列的快照序列
    pub snapshots: Vec<MetricsSnapshot>,
}
