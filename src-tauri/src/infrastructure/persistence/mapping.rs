//! ClipboardRow / ThumbRow ↔ domain 实体的映射。
//! 缩略图只取 thumb_png，避免把原图 BLOB 拉进列表查询。

use std::collections::HashMap;

use diesel::SqliteConnection;
use diesel::prelude::*;

use super::SqliteClipboardRepository;
use crate::domain::entity::ClipboardItem;
use crate::domain::value_object::{ContentKind, ImageMeta};
use crate::infrastructure::image_codec::png_to_data_url;
use crate::infrastructure::schema::{clipboard_images, clipboard_items, item_tags, tags};

/// 数据库行映射（domain 实体 ↔ 表行）
#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = clipboard_items)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub(super) struct ClipboardRow {
    /// 条目主键（数据库自增 id）。
    pub(super) id: i32,
    /// 条目文本内容（图片条目为占位文本或提示）。
    pub(super) content: String,
    /// 内容类型字符串，与 `ContentKind::as_str` 对应。
    pub(super) kind: String,
    /// 是否为链接，用于 URL 筛选索引；本模块只查询不消费。
    #[allow(dead_code)]
    pub(super) is_url: bool,
    /// 内容指纹，用于短期去重与备份导入判重。
    pub(super) fingerprint: String,
    /// 是否置顶，排序时置顶优先。
    pub(super) pinned: bool,
    /// 创建时间（Unix 毫秒），作为默认排序依据。
    pub(super) created_at: i64,
    /// 手动排序值，由拖拽重排写入；本模块只查询不消费。
    #[allow(dead_code)]
    pub(super) sort_order: i64,
    /// 复制来源应用名，老条目为 NULL。
    pub(super) source_app: Option<String>,
    /// 复制来源窗口标题，老条目为 NULL。
    pub(super) source_title: Option<String>,
    /// 富文本 HTML，纯文本条目为 NULL。
    pub(super) html: Option<String>,
}

/// 插入用结构
#[derive(Insertable)]
#[diesel(table_name = clipboard_items)]
pub(super) struct NewClipboardRow<'a> {
    /// 文本内容，借用自领域实体。
    pub(super) content: &'a str,
    /// 内容类型字符串。
    pub(super) kind: &'a str,
    /// 是否为链接，由文本内容解析得出。
    pub(super) is_url: bool,
    /// 内容指纹字符串。
    pub(super) fingerprint: &'a str,
    /// 是否置顶。
    pub(super) pinned: bool,
    /// 创建时间（Unix 毫秒）。
    pub(super) created_at: i64,
    /// 排序值，插入时设为创建时间负值以便按时间倒序。
    pub(super) sort_order: i64,
    /// 复制来源应用名； Diesel 的 Nullable<Text> 插入需要 owned 值。
    pub(super) source_app: Option<String>,
    /// 复制来源窗口标题。
    pub(super) source_title: Option<String>,
    /// 富文本 HTML；体积可能较大，插入时 clone 一次。
    pub(super) html: Option<String>,
}

/// 标签行
#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = tags)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub(super) struct TagRow {
    /// 标签主键。
    pub(super) id: i32,
    /// 标签名。
    pub(super) name: String,
    /// 可选颜色。
    pub(super) color: Option<String>,
}

/// 标签插入行
#[derive(Insertable)]
#[diesel(table_name = tags)]
pub(super) struct NewTagRow<'a> {
    /// 标签名。
    pub(super) name: &'a str,
    /// 可选颜色；Diesel 的 Nullable<Text> 插入需要 owned 值。
    pub(super) color: Option<String>,
    /// 创建时间。
    pub(super) created_at: i64,
}

/// 条目—标签关联插入行
#[derive(Insertable)]
#[diesel(table_name = item_tags)]
pub(super) struct NewItemTagRow {
    /// 条目主键。
    pub(super) item_id: i32,
    /// 标签主键。
    pub(super) tag_id: i32,
}

/// 列表用的图片行：只取缩略图，绝不把原图 BLOB 读进内存。
/// 一页 40 条里可能有十几张图，读原图会让每页多传几十 MB。
#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = clipboard_images)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub(super) struct ThumbRow {
    /// 所属条目主键，与 `clipboard_items.id` 对应。
    pub(super) item_id: i32,
    /// 缩略图 PNG 字节，用于生成前端 data URL。
    pub(super) thumb_png: Vec<u8>,
    /// 原图宽度（像素）。
    pub(super) width: i32,
    /// 原图高度（像素）。
    pub(super) height: i32,
}

/// 插入图片用结构
#[derive(Insertable)]
#[diesel(table_name = clipboard_images)]
pub(super) struct NewImageRow<'a> {
    /// 关联条目主键。
    pub(super) item_id: i32,
    /// 原图 PNG 字节，粘贴时写回剪贴板。
    pub(super) png: &'a [u8],
    /// 缩略图 PNG 字节，列表展示用。
    pub(super) thumb_png: &'a [u8],
    /// 原图宽度（像素）。
    pub(super) width: i32,
    /// 原图高度（像素）。
    pub(super) height: i32,
}

impl SqliteClipboardRepository {
    /// 批量取条目标签名：一次 join 查询，避免逐条 N+1。
    /// 调用方已持有连接，故直接传 conn，不能重入仓储的 Mutex。
    ///
    /// # 参数
    /// - `conn`: 当前数据库连接。
    /// - `item_ids`: 待查询的条目主键列表。
    ///
    /// # 返回
    /// 条目 id → 标签名列表（按名称升序）的映射；查询失败时记日志并返回空映射。
    pub(super) fn load_tags(conn: &mut SqliteConnection, item_ids: &[i32]) -> HashMap<i32, Vec<String>> {
        if item_ids.is_empty() {
            return HashMap::new();
        }
        let rows: Vec<(i32, String)> = item_tags::table
            .inner_join(tags::table)
            .filter(item_tags::item_id.eq_any(item_ids))
            .select((item_tags::item_id, tags::name))
            .order((item_tags::item_id.asc(), tags::name.asc()))
            .load(conn)
            .unwrap_or_else(|e| {
                log::warn!("批量读取条目标签失败: {e}");
                Vec::new()
            });
        let mut result: HashMap<i32, Vec<String>> = HashMap::new();
        for (item_id, name) in rows {
            result.entry(item_id).or_default().push(name);
        }
        result
    }

    /// 行 + 可选缩略图 + 标签 → 实体。
    ///
    /// # 参数
    /// - `row`: 从 `clipboard_items` 读出的条目行。
    /// - `image`: 对应的缩略图行；`None` 表示文本条目或没有图片。
    /// - `tags`: 该条目的标签名列表，无标签传空。
    ///
    /// # 返回
    /// 组装好的领域实体 `ClipboardItem`，缩略图转为 data URL。
    pub(super) fn row_to_item(row: ClipboardRow, image: Option<ThumbRow>, tags: Vec<String>) -> ClipboardItem {
        let image_meta = image.map(|img| ImageMeta {
            width: u32::try_from(img.width).unwrap_or(0),
            height: u32::try_from(img.height).unwrap_or(0),
            thumbnail: png_to_data_url(&img.thumb_png),
        });
        ClipboardItem {
            id: i64::from(row.id),
            content: row.content,
            kind: ContentKind::from_value(&row.kind),
            fingerprint: row.fingerprint,
            pinned: row.pinned,
            created_at: row.created_at,
            image_meta,
            source_app: row.source_app,
            source_title: row.source_title,
            html: row.html,
            tags,
        }
    }

    /// 单行水合：图片条目回查一次缩略图后组装成实体。
    /// 读取失败只记日志，条目本身仍返回（无缩略图）。
    ///
    /// # 参数
    /// - `conn`: 用于回查缩略图的数据库连接。
    /// - `row`: 待水合的条目行。
    ///
    /// # 返回
    /// 补齐图片元信息后的领域实体。
    pub(super) fn hydrate(&self, conn: &mut SqliteConnection, row: ClipboardRow) -> ClipboardItem {
        let image = if row.kind == ContentKind::Image.as_str() {
            clipboard_images::table
                .find(row.id)
                .select(ThumbRow::as_select())
                .first(conn)
                .map_err(|e| log::warn!("读取条目图片元数据失败: {e}"))
                .ok()
        } else {
            None
        };
        let tags = Self::load_tags(conn, &[row.id]).remove(&row.id).unwrap_or_default();
        Self::row_to_item(row, image, tags)
    }

    /// 批量水合：只查缩略图，一次查询完成，避免逐行 N+1 与大 BLOB 传输。
    ///
    /// # 参数
    /// - `conn`: 用于批量查询缩略图的数据库连接。
    /// - `rows`: 当前页的条目行，函数按图片类型筛出需要补缩略图的 id。
    ///
    /// # 返回
    /// 与 `rows` 顺序一致的实体列表；缩略图读取失败时对应条目仍返回但无图片元信息。
    pub(super) fn hydrate_all(&self, conn: &mut SqliteConnection, rows: Vec<ClipboardRow>) -> Vec<ClipboardItem> {
        let image_ids: Vec<i32> = rows
            .iter()
            .filter(|row| row.kind == ContentKind::Image.as_str())
            .map(|row| row.id)
            .collect();
        let mut images: HashMap<i32, ThumbRow> = if image_ids.is_empty() {
            HashMap::new()
        } else {
            clipboard_images::table
                .filter(clipboard_images::item_id.eq_any(&image_ids))
                .select(ThumbRow::as_select())
                .load(conn)
                .unwrap_or_else(|e| {
                    log::warn!("批量读取条目缩略图失败: {e}");
                    Vec::new()
                })
                .into_iter()
                .map(|img: ThumbRow| (img.item_id, img))
                .collect()
        };
        // 标签与缩略图都批量查，一页 40 条只多一次 join 查询
        let all_ids: Vec<i32> = rows.iter().map(|row| row.id).collect();
        let mut tags_by_item = Self::load_tags(conn, &all_ids);
        rows.into_iter()
            .map(|row| {
                let image = if row.kind == ContentKind::Image.as_str() {
                    images.remove(&row.id)
                } else {
                    None
                };
                let tags = tags_by_item.remove(&row.id).unwrap_or_default();
                Self::row_to_item(row, image, tags)
            })
            .collect()
    }
}
