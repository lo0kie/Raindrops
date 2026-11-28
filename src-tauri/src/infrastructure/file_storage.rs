//! 文件写入实现：把应用层的 FileStoragePort 落到本地文件系统。

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::application::port::FileStoragePort;

/// 本地文件系统实现：把应用层的文件读写端口落到 std::fs。
pub struct SystemFileStorage;

impl FileStoragePort for SystemFileStorage {
    /// 递归创建目录，已存在时视为成功。
    ///
    /// # 参数
    /// - `path`: 目标目录路径。
    ///
    /// # 返回
    /// `Ok(())` 表示目录可用；`Err` 为文件系统错误信息。
    fn ensure_dir(&self, path: &Path) -> Result<(), String> {
        std::fs::create_dir_all(path).map_err(|e| format!("创建目录失败: {e}"))
    }

    /// 将字节内容整体写入指定文件（覆盖已有内容）。
    ///
    /// # 参数
    /// - `path`: 目标文件路径。
    /// - `contents`: 待写入的字节内容。
    ///
    /// # 返回
    /// `Ok(())` 表示写入成功；`Err` 为文件系统错误信息。
    fn write(&self, path: &Path, contents: &[u8]) -> Result<(), String> {
        std::fs::write(path, contents).map_err(|e| format!("写入文件失败: {e}"))
    }

    /// 一次性读取文件全部字节。
    ///
    /// # 参数
    /// - `path`: 待读取文件路径。
    ///
    /// # 返回
    /// `Ok(Vec<u8>)` 为文件内容；`Err` 为文件系统错误信息。
    fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|e| format!("读取文件失败: {e}"))
    }

    /// 创建（或截断）文件并返回带缓冲的写入器，供流式写备份使用。
    ///
    /// # 参数
    /// - `path`: 待创建文件路径。
    ///
    /// # 返回
    /// `Ok(Box<dyn Write + Send>)` 为可跨线程使用的缓冲写入器；`Err` 为创建失败信息。
    fn create(&self, path: &Path) -> Result<Box<dyn Write + Send>, String> {
        let file = File::create(path).map_err(|e| format!("创建文件失败: {e}"))?;
        Ok(Box::new(BufWriter::new(file)))
    }

    /// 查询文件字节数，用于导入前的大小预检。
    ///
    /// # 参数
    /// - `path`: 待查询文件路径。
    ///
    /// # 返回
    /// `Ok(len)` 为文件字节数；`Err` 为读取元数据失败信息。
    fn len(&self, path: &Path) -> Result<u64, String> {
        std::fs::metadata(path)
            .map(|meta| meta.len())
            .map_err(|e| format!("读取文件信息失败: {e}"))
    }

    /// 删除指定文件，用于清理失败导入的临时文件。
    ///
    /// # 参数
    /// - `path`: 待删除文件路径。
    ///
    /// # 返回
    /// `Ok(())` 表示删除成功；`Err` 为文件系统错误信息。
    fn remove(&self, path: &Path) -> Result<(), String> {
        std::fs::remove_file(path).map_err(|e| format!("删除文件失败: {e}"))
    }
}
