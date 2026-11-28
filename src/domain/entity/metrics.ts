// 系统资源指标：字段与 Rust 侧 domain/metrics.rs 一一对应（camelCase）。
/** 单次系统资源快照；采集不到的平台字段为 null */
export interface MetricsSnapshot {
  /** 采样时刻的 Unix 毫秒时间戳 */
  timestamp: number;
  /** 进程常驻内存（字节） */
  processRssBytes: number | null;
  /** 系统物理内存总量（字节） */
  systemTotalBytes: number | null;
  /** 系统当前可用物理内存（字节） */
  systemAvailableBytes: number | null;
  /** 系统内存已用百分比（0–100） */
  systemUsedPercent: number | null;
  /** 数据目录所在磁盘总容量（字节） */
  diskTotalBytes: number | null;
  /** 数据目录所在磁盘可用空间（字节） */
  diskAvailableBytes: number | null;
  /** 应用数据目录占用（字节） */
  appDataBytes: number | null;
  /** 数据库文件字节数 */
  databaseBytes: number | null;
  /** 进程累计 CPU 时间（秒） */
  processCpuSeconds: number | null;
  /** 进程自启动以来的运行时间（秒） */
  uptimeSeconds: number;
}

/** 历史曲线响应：采样间隔 + 按时间升序排列的快照序列 */
export interface MetricsHistory {
  /** 相邻两次采样的目标间隔（秒） */
  intervalSeconds: number;
  /** 本次返回的快照点数 */
  retained: number;
  /** 快照序列 */
  snapshots: MetricsSnapshot[];
}
