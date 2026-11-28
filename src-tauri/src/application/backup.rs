//! 历史记录备份格式与导入导出用例。
//! 备份为 JSON：文本直接保存，图片保存原始 PNG 的 base64。
//! 导出按页流式写出；导入先完整校验/解码/去重，再在一个事务里批量写入，
//! 避免中途失败留下“导入了一半”的数据。

use std::collections::HashSet;
use std::io::Write;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::application::service::AppState;
use crate::domain::entity::{ClipboardItem, now_millis};
use crate::domain::repository::ImportEntry;
use crate::domain::value_object::{ContentKind, HistoryFilter};

/// 备份文件格式版本号，高于此版本的备份拒绝导入
const BACKUP_VERSION: u32 = 1;
/// 导出时每页读取的条数
const EXPORT_CHUNK: i64 = 200;
/// 导入文件大小上限
pub const MAX_BACKUP_BYTES: u64 = 64 * 1024 * 1024;
/// 导入条目数上限
pub const MAX_BACKUP_ITEMS: usize = 50_000;

/// 备份文件中的单条历史记录：文本直接保存，图片额外携带原始 PNG 的 base64
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupItem {
    /// 文本内容，或图片的描述文本
    pub content: String,
    /// 内容类型：文本或图片
    pub kind: ContentKind,
    /// 内容指纹，导入时用于去重
    pub fingerprint: String,
    /// 是否置顶
    pub pinned: bool,
    /// 创建时间（Unix 毫秒）
    pub created_at: i64,
    /// 仅图片条目有值：原始 PNG 的 base64
    #[serde(default)]
    pub image_png: Option<String>,
    /// 复制来源应用名（旧备份缺字段时为 None）
    #[serde(default)]
    pub source_app: Option<String>,
    /// 复制来源窗口标题（旧备份缺字段时为 None）
    #[serde(default)]
    pub source_title: Option<String>,
    /// 富文本 HTML（旧备份缺字段时为 None）
    #[serde(default)]
    pub html: Option<String>,
    /// 自定义标签名列表（旧备份缺字段时为空）
    #[serde(default)]
    pub tags: Vec<String>,
}

/// 备份文件根节点：带版本号以便拒绝不兼容格式，按导出时间归档
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    /// 备份格式版本号，高于当前版本将拒绝导入
    pub version: u32,
    /// 导出时间（Unix 毫秒）
    pub exported_at: i64,
    /// 备份的历史记录列表
    pub items: Vec<BackupItem>,
}

/// 流式写出备份：按页读取历史并逐条序列化，避免把所有图片 base64 同时放进内存。
///
/// # 参数
/// - `state`: 应用共享状态，提供历史仓储与图片原图读取能力
/// - `writer`: 备份 JSON 的输出目标；按页写入以控制内存占用
///
/// # 返回
/// 成功返回实际导出的条目数；读取仓储、编码或写入失败返回错误信息。
pub fn write_backup<W: Write>(state: &AppState, writer: &mut W) -> Result<usize, String> {
    let filter = HistoryFilter::default();
    let total = state.repository.count(&filter)?.max(0);
    write!(
        writer,
        "{{\"version\":{},\"exportedAt\":{},\"items\":[",
        BACKUP_VERSION,
        now_millis()
    )
    .map_err(|e| format!("写入备份失败: {e}"))?;

    let mut offset = 0i64;
    let mut first = true;
    let mut exported = 0usize;
    while offset < total {
        let items = state.repository.page(&filter, offset, EXPORT_CHUNK)?;
        if items.is_empty() {
            break;
        }
        for item in items {
            let image_png = if item.kind.has_attachment() {
                let png = state
                    .repository
                    .get_image_png(item.id)?
                    .ok_or_else(|| format!("图片 {} 的数据缺失", item.id))?;
                Some(base64::engine::general_purpose::STANDARD.encode(png))
            } else {
                None
            };
            let record = BackupItem {
                content: item.content,
                kind: item.kind,
                fingerprint: item.fingerprint,
                pinned: item.pinned,
                created_at: item.created_at,
                image_png,
                source_app: item.source_app,
                source_title: item.source_title,
                html: item.html,
                tags: item.tags,
            };
            if !first {
                writer.write_all(b",").map_err(|e| format!("写入备份失败: {e}"))?;
            }
            first = false;
            serde_json::to_writer(&mut *writer, &record).map_err(|e| format!("序列化备份失败: {e}"))?;
            exported += 1;
        }
        offset += EXPORT_CHUNK;
    }

    writer.write_all(b"]}").map_err(|e| format!("写入备份失败: {e}"))?;
    writer.flush().map_err(|e| format!("写入备份失败: {e}"))?;
    Ok(exported)
}

/// 合并备份到现有历史；返回新增条数，指纹已存在的条目跳过。
/// 全部解析/解码/去重完成后才进入事务写入。
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储与图片编解码端口
/// - `backup`: 待导入的备份文件，含版本号与历史条目列表
///
/// # 返回
/// 成功返回实际新增的条目数；版本过高、条目超限、图片数据缺失/解码失败返回错误信息。
pub fn import_backup(state: &AppState, backup: BackupFile) -> Result<usize, String> {
    if backup.version > BACKUP_VERSION {
        return Err(format!("备份版本 {} 暂不支持", backup.version));
    }
    if backup.items.len() > MAX_BACKUP_ITEMS {
        return Err(format!("备份条目过多（上限 {MAX_BACKUP_ITEMS} 条）"));
    }

    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for record in backup.items {
        match record.kind {
            ContentKind::Text => {
                if !seen.insert(record.fingerprint.clone()) {
                    continue;
                }
                if state.repository.find_by_fingerprint(&record.fingerprint)?.is_some() {
                    continue;
                }
                let mut item = ClipboardItem::new_text(record.content);
                item.fingerprint = record.fingerprint;
                item.pinned = record.pinned;
                item.created_at = record.created_at;
                item.source_app = record.source_app;
                item.source_title = record.source_title;
                item.html = record.html;
                item.tags = record.tags;
                entries.push(ImportEntry {
                    item,
                    png: None,
                    thumb_png: None,
                });
            }
            ContentKind::Image => {
                let encoded = record
                    .image_png
                    .ok_or_else(|| format!("图片 {} 缺少 PNG 数据", record.created_at))?;
                let png = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .map_err(|e| format!("图片数据解码失败: {e}"))?;
                let prepared = state.image_codec.prepare_png(&png)?;
                if !seen.insert(prepared.fingerprint.clone()) {
                    continue;
                }
                if state.repository.find_by_fingerprint(&prepared.fingerprint)?.is_some() {
                    continue;
                }
                let item = ClipboardItem {
                    id: 0,
                    content: record.content,
                    kind: ContentKind::Image,
                    fingerprint: prepared.fingerprint,
                    pinned: record.pinned,
                    created_at: record.created_at,
                    image_meta: Some(prepared.meta),
                    source_app: record.source_app,
                    source_title: record.source_title,
                    html: record.html,
                    tags: record.tags,
                };
                entries.push(ImportEntry {
                    item,
                    png: Some(png),
                    thumb_png: Some(prepared.thumb_png),
                });
            }
        }
    }

    let imported = entries.len();
    state.repository.insert_batch(&entries)?;
    Ok(imported)
}
