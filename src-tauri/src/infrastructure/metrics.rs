//! 系统资源采集：进程内存、系统内存、磁盘空间、应用数据占用与运行时长。
//! 有界环形缓冲按固定间隔采样；任一指标采集失败只留 None，不影响其他字段与调用方。

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use crate::application::port::MetricsPort;
use crate::domain::metrics::{MetricsHistory, MetricsSnapshot};

/// 默认采样间隔（秒）
pub const DEFAULT_INTERVAL_SECONDS: u64 = 5;
/// 默认保留的采样点数（5 秒 × 240 = 20 分钟）
pub const DEFAULT_CAPACITY: usize = 240;

/// 系统资源采集器：持有采样起点与路径，缓冲区只保留最近 capacity 个快照。
pub struct SystemMetrics {
    /// 进程启动时刻，用于计算运行时长
    started: Instant,
    /// 应用数据目录，用于统计占用与所在磁盘
    data_dir: PathBuf,
    /// 数据库文件路径
    db_path: PathBuf,
    /// 采样间隔（秒）
    interval_seconds: u64,
    /// 最多保留的采样点数（VecDeque 容量会自动增长，必须单独记住上限）
    capacity: usize,
    /// 有界环形缓冲
    history: Mutex<VecDeque<MetricsSnapshot>>,
}

impl SystemMetrics {
    /// 创建采集器并预置一个空缓冲。
    ///
    /// # 参数
    /// - `data_dir`: 应用数据目录，用于统计目录占用与所在磁盘
    /// - `db_path`: 数据库文件路径，单独统计其字节数
    ///
    /// # 返回
    /// 使用默认采样间隔与容量的采集器。
    pub fn new(data_dir: PathBuf, db_path: PathBuf) -> Self {
        Self::with_capacity(data_dir, db_path, DEFAULT_INTERVAL_SECONDS, DEFAULT_CAPACITY)
    }

    /// 可指定采样间隔与容量的构造函数，供测试调整。
    ///
    /// # 参数
    /// - `data_dir`: 应用数据目录
    /// - `db_path`: 数据库文件路径
    /// - `interval_seconds`: 采样间隔（秒）
    /// - `capacity`: 最多保留的快照数
    ///
    /// # 返回
    /// 配置完成的采集器；capacity 为 0 时不保留历史。
    pub fn with_capacity(data_dir: PathBuf, db_path: PathBuf, interval_seconds: u64, capacity: usize) -> Self {
        Self {
            started: Instant::now(),
            data_dir,
            db_path,
            interval_seconds,
            capacity,
            history: Mutex::new(VecDeque::with_capacity(capacity)),
        }
    }

    /// 采样一次并追加到环形缓冲；超出容量时丢弃最旧的点。
    ///
    /// # 返回
    /// 本次采集到的快照。
    pub fn sample_and_record(&self) -> MetricsSnapshot {
        let snapshot = self.collect();
        if self.capacity == 0 {
            return snapshot;
        }
        if let Ok(mut history) = self.history.lock() {
            history.push_back(snapshot.clone());
            while history.len() > self.capacity {
                history.pop_front();
            }
        }
        snapshot
    }

    /// 采集当前时刻的快照，不写入历史。
    ///
    /// # 返回
    /// 各平台不支持或采集失败的字段为 None。
    fn collect(&self) -> MetricsSnapshot {
        let (rss, system_total, system_available) = platform_memory();
        let system_used_percent = match (system_total, system_available) {
            (Some(total), Some(available)) if total > 0 => {
                Some(((total - available.min(total)) as f64 / total as f64) * 100.0)
            }
            _ => None,
        };
        let (disk_total, disk_available) = platform_disk(&self.data_dir);
        MetricsSnapshot {
            timestamp: now_millis(),
            process_rss_bytes: rss,
            system_total_bytes: system_total,
            system_available_bytes: system_available,
            system_used_percent,
            disk_total_bytes: disk_total,
            disk_available_bytes: disk_available,
            app_data_bytes: dir_size(&self.data_dir),
            database_bytes: file_size(&self.db_path),
            process_cpu_seconds: platform_cpu_seconds(),
            uptime_seconds: self.started.elapsed().as_secs(),
        }
    }
}

impl MetricsPort for SystemMetrics {
    /// 立即采集一次快照（不写入历史，避免查询行为污染曲线）。
    ///
    /// # 返回
    /// 当前时刻的资源快照。
    fn sample(&self) -> MetricsSnapshot {
        self.collect()
    }

    /// 读取环形缓冲中的历史快照。
    ///
    /// # 参数
    /// - `limit`: 最多返回的点数，0 表示返回全部
    ///
    /// # 返回
    /// 含采样间隔与快照序列的历史响应。
    fn history(&self, limit: usize) -> MetricsHistory {
        let history = self.history.lock().map(|h| h.clone()).unwrap_or_default();
        let snapshots: Vec<MetricsSnapshot> = if limit == 0 {
            history.into_iter().collect()
        } else {
            history
                .into_iter()
                .rev()
                .take(limit)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        };
        MetricsHistory {
            interval_seconds: self.interval_seconds,
            retained: snapshots.len(),
            snapshots,
        }
    }
}

/// 当前 Unix 毫秒时间戳。
fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 单个文件字节数；文件不存在或读取失败返回 None。
fn file_size(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.len())
}

/// 递归统计目录占用；路径不存在或读取失败返回 None。
/// 只统计普通文件，忽略符号链接指向的外部内容，避免重复计数。
fn dir_size(path: &Path) -> Option<u64> {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).ok()?;
        for entry in entries.flatten() {
            let ty = entry.file_type().ok()?;
            if ty.is_dir() {
                stack.push(entry.path());
            } else if ty.is_file() {
                total += entry.metadata().ok()?.len();
            }
        }
    }
    Some(total)
}

/// 进程内存 RSS、系统内存总量与可用量。
#[cfg(target_os = "windows")]
fn platform_memory() -> (Option<u64>, Option<u64>, Option<u64>) {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let rss = unsafe {
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        match GetProcessMemoryInfo(
            windows::Win32::System::Threading::GetCurrentProcess(),
            &mut counters,
            size,
        ) {
            Ok(()) => Some(counters.WorkingSetSize as u64),
            Err(_) => None,
        }
    };
    let (total, available) = unsafe {
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        match GlobalMemoryStatusEx(&mut status) {
            Ok(()) => (Some(status.ullTotalPhys), Some(status.ullAvailPhys)),
            Err(_) => (None, None),
        }
    };
    (rss, total, available)
}

/// Linux 从 /proc 读取（VmRSS 单位 kB）；macOS 与非 Windows 平台暂不支持，返回 None。
#[cfg(target_os = "linux")]
fn platform_memory() -> (Option<u64>, Option<u64>, Option<u64>) {
    let rss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("VmRSS:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|kb| kb.parse::<u64>().ok())
        })
        .map(|kb| kb * 1024);
    let mut total = None;
    let mut available = None;
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("MemTotal:") => total = parts.next().and_then(|v| v.parse::<u64>().ok()).map(|kb| kb * 1024),
                Some("MemAvailable:") => {
                    available = parts.next().and_then(|v| v.parse::<u64>().ok()).map(|kb| kb * 1024)
                }
                _ => {}
            }
        }
    }
    (rss, total, available)
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn platform_memory() -> (Option<u64>, Option<u64>, Option<u64>) {
    (None, None, None)
}

/// 数据目录所在磁盘的总量与可用空间。
#[cfg(target_os = "windows")]
fn platform_disk(path: &Path) -> (Option<u64>, Option<u64>) {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::HSTRING;

    let wide = path.to_string_lossy();
    let dir = HSTRING::from(wide.as_ref());
    let mut available = 0u64;
    let mut total = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(&dir, None, Some(&mut total), Some(&mut available)).is_ok() };
    if ok {
        (Some(total), Some(available))
    } else {
        (None, None)
    }
}

#[cfg(not(target_os = "windows"))]
fn platform_disk(_path: &Path) -> (Option<u64>, Option<u64>) {
    (None, None)
}

/// 进程累计 CPU 使用时间（秒）。Windows 用 GetProcessTimes，其余平台返回 None。
#[cfg(target_os = "windows")]
fn platform_cpu_seconds() -> Option<f64> {
    use std::mem::MaybeUninit;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    let mut creation = MaybeUninit::zeroed();
    let mut exit = MaybeUninit::zeroed();
    let mut kernel = MaybeUninit::zeroed();
    let mut user = MaybeUninit::zeroed();
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            creation.as_mut_ptr(),
            exit.as_mut_ptr(),
            kernel.as_mut_ptr(),
            user.as_mut_ptr(),
        )
        .is_ok()
    };
    if !ok {
        return None;
    }
    let kernel_time = unsafe { kernel.assume_init() };
    let user_time = unsafe { user.assume_init() };
    // FILETIME 是 100ns 为单位的 64 位值，按高低 32 位手工相加避免溢出
    let low = kernel_time.dwLowDateTime as u64 + user_time.dwLowDateTime as u64;
    let high = kernel_time.dwHighDateTime as u64 + user_time.dwHighDateTime as u64 + (low >> 32);
    let ticks = (high << 32) | (low & 0xFFFF_FFFF);
    Some(ticks as f64 / 10_000_000.0)
}

#[cfg(not(target_os = "windows"))]
fn platform_cpu_seconds() -> Option<f64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collector(capacity: usize) -> SystemMetrics {
        SystemMetrics::with_capacity(
            std::env::temp_dir().join("raindrops-metrics-test"),
            std::env::temp_dir().join("raindrops-metrics-test.db"),
            1,
            capacity,
        )
    }

    /// 环形缓冲超过容量时丢弃最旧的点，保留最新的点
    #[test]
    fn ring_buffer_keeps_latest() {
        let metrics = collector(3);
        for _ in 0..5 {
            metrics.sample_and_record();
        }
        assert_eq!(metrics.history(0).retained, 3);
        assert_eq!(metrics.history(0).snapshots.len(), 3);
    }

    /// limit 只取最近的 N 个点，且顺序保持时间升序
    #[test]
    fn history_limit_returns_latest_in_order() {
        let metrics = collector(5);
        for _ in 0..5 {
            metrics.sample_and_record();
        }
        let limited = metrics.history(2);
        assert_eq!(limited.snapshots.len(), 2);
        assert!(limited.snapshots[0].timestamp <= limited.snapshots[1].timestamp);
    }

    /// sample 不写入历史，避免查询行为污染曲线
    #[test]
    fn sample_does_not_record() {
        let metrics = collector(5);
        metrics.sample();
        assert_eq!(metrics.history(0).retained, 0);
    }
}
