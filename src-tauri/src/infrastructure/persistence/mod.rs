//! SQLite 仓储实现：基于 Diesel ORM 的 query builder，无手写 CRUD SQL。
//! 拆分为 mapping（行映射）、migrations（建表迁移）、settings（设置仓储）三个子模块。

mod mapping;
mod migrations;
mod settings;

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use crate::domain::value_object::ImageMeta;
use mapping::{ClipboardRow, NewClipboardRow, NewImageRow};

use diesel::SqliteConnection;
use diesel::prelude::*;
use diesel::sql_types::{Bool, Text};

use crate::domain::entity::{ClipboardItem, Tag, now_millis};
use crate::domain::repository::{ClipboardRepository, ImportEntry};
use crate::domain::value_object::{ContentKind, HistoryFilter, contains_url};
use crate::infrastructure::image_codec::png_to_data_url;
use crate::infrastructure::schema::{clipboard_images, clipboard_items, item_tags, tags};
use mapping::{NewItemTagRow, NewTagRow, TagRow};

/// 一次裁剪最多删除的行数；正常情况下每次只多出 1 行，批量导入才可能更多
const TRIM_BATCH: i64 = 200;
/// 首页查询缓存上限：只缓存 offset=0 的页，避免缓存过多缩略图
const PAGE_CACHE_LIMIT: usize = 8;
/// 计数缓存上限
const COUNT_CACHE_LIMIT: usize = 32;

/// 首页查询缓存键：条件与分页大小完全一致才可复用
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PageCacheKey {
    /// 关键词
    keyword: Option<String>,
    /// 内容类型
    kind: Option<&'static str>,
    /// 仅 URL
    url_only: bool,
    /// 每页条数
    limit: i64,
    /// 标签筛选（按标签名）
    tag: Option<String>,
}

/// 计数缓存键；分页大小不影响总数
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CountCacheKey {
    /// 关键词
    keyword: Option<String>,
    /// 内容类型
    kind: Option<&'static str>,
    /// 仅 URL
    url_only: bool,
    /// 标签筛选（按标签名）
    tag: Option<String>,
}

/// 查询缓存：写操作后整体清空，避免复杂的增量失效
#[derive(Debug, Default)]
struct QueryCache {
    /// 首页结果
    pages: HashMap<PageCacheKey, Vec<ClipboardItem>>,
    /// 各筛选条件的总数
    counts: HashMap<CountCacheKey, i64>,
}

/// SQLite 仓储：用 Diesel 查询构造器实现历史与设置的持久化，连接由 Mutex 包装以跨线程共享。
pub struct SqliteClipboardRepository {
    // SqliteConnection 非 Sync，用 Mutex 包装以满足 Tauri state 的 Send + Sync 要求
    /// 受互斥锁保护的 SQLite 连接，使仓储可跨线程共享；锁中毒时不视为致命错误。
    pub(super) conn: Mutex<SqliteConnection>,
    /// 首页与计数查询缓存；任何写操作后整体失效
    cache: Mutex<QueryCache>,
    /// FTS5 全文索引是否可用；不可用时搜索回退 LIKE
    fts_enabled: bool,
}

impl SqliteClipboardRepository {
    /// 获取数据库连接守卫，供所有仓储方法串行访问同一连接。
    ///
    /// # 返回
    /// `Ok(MutexGuard)` 为连接守卫；`Err` 为互斥锁中毒信息。
    fn lock_conn(&self) -> Result<MutexGuard<'_, SqliteConnection>, String> {
        self.conn.lock().map_err(|e| format!("数据库连接锁失败: {e}"))
    }

    /**
     * 清空查询缓存；任何写入、删除、排序或裁剪后调用。
     * @returns 无返回值；缓存锁异常时只跳过缓存，不影响数据库操作
     */
    fn invalidate_query_cache(&self) {
        match self.cache.lock() {
            Ok(mut cache) => {
                cache.pages.clear();
                cache.counts.clear();
            }
            Err(e) => log::warn!("查询缓存锁异常，跳过失效: {e}"),
        }
    }

    /**
     * FTS5 匹配串：关键词至少 3 个字符才走 trigram 索引，内部双引号转义后包成短语。
     * @param keyword - 用户输入的关键词
     * @returns 可用于 `MATCH` 的绑定值；过短或 FTS 不可用时为 None
     */
    fn fts_match_query(&self, keyword: &str) -> Option<String> {
        if !self.fts_enabled || keyword.chars().count() < 3 {
            return None;
        }
        Some(format!("\"{}\"", keyword.replace('"', "\"\"")))
    }

    /// 事务内确保标签存在并返回其 id；同名标签直接复用，避免导入备份时重复创建。
    ///
    /// # 参数
    /// - `conn`: 已开启事务的连接，不自行加锁。
    /// - `name`: 标签名（调用方已 trim）。
    ///
    /// # 返回
    /// 标签主键；查询或插入失败返回 Diesel 错误。
    fn ensure_tag_id(conn: &mut SqliteConnection, name: &str) -> Result<i32, diesel::result::Error> {
        let existing: Option<i32> = tags::table
            .filter(tags::name.eq(name))
            .select(tags::id)
            .first(conn)
            .optional()?;
        if let Some(id) = existing {
            return Ok(id);
        }
        diesel::insert_into(tags::table)
            .values(NewTagRow {
                name,
                color: None,
                created_at: now_millis(),
            })
            .returning(tags::id)
            .get_result(conn)
    }

    /// 判断条目是否为链接：仅文本类型且内容含 URL 时标记为真。
    ///
    /// # 参数
    /// - `item`: 待判断的领域条目。
    ///
    /// # 返回
    /// `true` 表示应写入 `is_url` 标记并进入 URL 筛选索引。
    fn is_url_item(item: &ClipboardItem) -> bool {
        item.kind.is_text() && contains_url(&item.content)
    }

    /// 刷新单条记录的时间戳与排序值；不自行加锁，供已持有连接的方法复用。
    ///
    /// # 参数
    /// - `conn`: 当前数据库连接
    /// - `id`: 条目主键（数据库 i32）
    /// - `now`: 当前 Unix 毫秒时间戳
    ///
    /// # 返回
    /// 成功返回 `Ok(())`；写库失败返回 Diesel 错误。
    fn touch_row(conn: &mut SqliteConnection, id: i32, now: i64) -> Result<(), diesel::result::Error> {
        diesel::update(clipboard_items::table.find(id))
            .set((
                clipboard_items::created_at.eq(now),
                clipboard_items::sort_order.eq(-now),
            ))
            .execute(conn)?;
        Ok(())
    }
}

impl ClipboardRepository for SqliteClipboardRepository {
    /// 插入单条文本/普通条目，返回数据库分配的主键与原始字段。
    ///
    /// # 参数
    /// - `item`: 待持久化的领域条目，其 `created_at` 同时决定初始排序值。
    ///
    /// # 返回
    /// `Ok(ClipboardItem)` 为带真实主键的已存条目；`Err` 为写库失败信息。
    fn insert(&self, item: &ClipboardItem) -> Result<ClipboardItem, String> {
        let mut conn = self.lock_conn()?;
        let new_row = NewClipboardRow {
            content: &item.content,
            kind: item.kind.as_str(),
            is_url: Self::is_url_item(item),
            fingerprint: &item.fingerprint,
            pinned: item.pinned,
            created_at: item.created_at,
            sort_order: -item.created_at,
            source_app: item.source_app.clone(),
            source_title: item.source_title.clone(),
            html: item.html.clone(),
        };
        let row: ClipboardRow = diesel::insert_into(clipboard_items::table)
            .values(&new_row)
            .returning(ClipboardRow::as_returning())
            .get_result(&mut *conn)
            .map_err(|e| format!("插入条目失败: {e}"))?;
        let saved = Self::row_to_item(row, None, Vec::new());
        self.invalidate_query_cache();
        Ok(saved)
    }

    /// 在事务中同时写入图片条目与其原图/缩略图 BLOB，避免半写入状态。
    ///
    /// # 参数
    /// - `item`: 图片领域条目，含指纹与图片元信息。
    /// - `png`: 原图 PNG 字节。
    /// - `thumb_png`: 缩略图 PNG 字节，用于列表展示。
    ///
    /// # 返回
    /// `Ok(ClipboardItem)` 为带真实主键和缩略图 data URL 的条目；`Err` 为事务失败信息。
    fn insert_image(&self, item: &ClipboardItem, png: &[u8], thumb_png: &[u8]) -> Result<ClipboardItem, String> {
        let mut conn = self.lock_conn()?;
        let new_row = NewClipboardRow {
            content: &item.content,
            kind: item.kind.as_str(),
            is_url: Self::is_url_item(item),
            fingerprint: &item.fingerprint,
            pinned: item.pinned,
            created_at: item.created_at,
            sort_order: -item.created_at,
            source_app: item.source_app.clone(),
            source_title: item.source_title.clone(),
            html: item.html.clone(),
        };
        // 用事务保证条目与图片同时写入
        let row: ClipboardRow = conn
            .transaction(|conn| {
                let item_row: ClipboardRow = diesel::insert_into(clipboard_items::table)
                    .values(&new_row)
                    .returning(ClipboardRow::as_returning())
                    .get_result(conn)?;
                let (w, h) = match &item.image_meta {
                    Some(meta) => (meta.width as i32, meta.height as i32),
                    None => (0, 0),
                };
                diesel::insert_into(clipboard_images::table)
                    .values(NewImageRow {
                        item_id: item_row.id,
                        png,
                        thumb_png,
                        width: w,
                        height: h,
                    })
                    .execute(conn)?;
                Ok(item_row)
            })
            .map_err(|e: diesel::result::Error| format!("插入图片失败: {e}"))?;
        // 插入路径正好持有条目与缩略图，直接组装，省掉一次回查；
        // 调用方已经算好 data URL 时直接复用，避免重复 base64
        let image_meta = item.image_meta.clone().map(|meta| ImageMeta {
            width: meta.width,
            height: meta.height,
            thumbnail: if meta.thumbnail.is_empty() {
                png_to_data_url(thumb_png)
            } else {
                meta.thumbnail
            },
        });
        self.invalidate_query_cache();
        Ok(ClipboardItem {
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
            tags: Vec::new(),
        })
    }

    /// 在一个事务中批量导入历史，图片条目附带原图与缩略图时一并写入。
    ///
    /// # 参数
    /// - `entries`: 待导入的条目列表，每项含领域条目与可选的图片字节。
    ///
    /// # 返回
    /// `Ok(())` 表示全部导入成功；任一失败则事务回滚并返回错误信息。空列表直接成功。
    fn insert_batch(&self, entries: &[ImportEntry]) -> Result<(), String> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut conn = self.lock_conn()?;
        conn.transaction(|conn| {
            for entry in entries {
                let new_row = NewClipboardRow {
                    content: &entry.item.content,
                    kind: entry.item.kind.as_str(),
                    is_url: Self::is_url_item(&entry.item),
                    fingerprint: &entry.item.fingerprint,
                    pinned: entry.item.pinned,
                    created_at: entry.item.created_at,
                    sort_order: -entry.item.created_at,
                    source_app: entry.item.source_app.clone(),
                    source_title: entry.item.source_title.clone(),
                    html: entry.item.html.clone(),
                };
                let item_row: ClipboardRow = diesel::insert_into(clipboard_items::table)
                    .values(&new_row)
                    .returning(ClipboardRow::as_returning())
                    .get_result(conn)?;
                if let (Some(png), Some(thumb_png)) = (entry.png.as_deref(), entry.thumb_png.as_deref()) {
                    let (width, height) = match &entry.item.image_meta {
                        Some(meta) => (meta.width as i32, meta.height as i32),
                        None => (0, 0),
                    };
                    diesel::insert_into(clipboard_images::table)
                        .values(NewImageRow {
                            item_id: item_row.id,
                            png,
                            thumb_png,
                            width,
                            height,
                        })
                        .execute(conn)?;
                }
                // 备份条目携带的标签：同名复用，关联已存在则忽略
                for tag_name in &entry.item.tags {
                    let tag_id = Self::ensure_tag_id(conn, tag_name)?;
                    diesel::insert_into(item_tags::table)
                        .values(NewItemTagRow {
                            item_id: item_row.id,
                            tag_id,
                        })
                        .on_conflict_do_nothing()
                        .execute(conn)?;
                }
            }
            Ok::<(), diesel::result::Error>(())
        })
        .map_err(|e: diesel::result::Error| format!("批量导入失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(())
    }

    /// 按主键查询单条历史，图片条目会回查缩略图。
    ///
    /// # 参数
    /// - `id`: 条目主键。
    ///
    /// # 返回
    /// `Ok(Some(item))` 为找到的条目；`Ok(None)` 表示不存在；`Err` 为查询失败信息。
    fn get_by_id(&self, id: i64) -> Result<Option<ClipboardItem>, String> {
        let mut conn = self.lock_conn()?;
        let row: Option<ClipboardRow> = clipboard_items::table
            .find(id as i32)
            .select(ClipboardRow::as_select())
            .first(&mut *conn)
            .optional()
            .map_err(|e| format!("查询条目失败: {e}"))?;
        Ok(row.map(|row| self.hydrate(&mut conn, row)))
    }

    /// 按条目主键读取原图 PNG（不读缩略图），供粘贴/导出使用。
    ///
    /// # 参数
    /// - `item_id`: 图片条目主键。
    ///
    /// # 返回
    /// `Ok(Some(png))` 为原图字节；`Ok(None)` 表示无图片记录；`Err` 为读取失败信息。
    fn get_image_png(&self, item_id: i64) -> Result<Option<Vec<u8>>, String> {
        let mut conn = self.lock_conn()?;
        clipboard_images::table
            .find(item_id as i32)
            .select(clipboard_images::png)
            .first::<Vec<u8>>(&mut *conn)
            .optional()
            .map_err(|e| format!("读取图片失败: {e}"))
    }

    /// 按筛选条件分页查询历史：置顶优先，其余按手动排序与时间倒序，批量补齐缩略图。
    ///
    /// # 参数
    /// - `filter`: 关键词、类型、仅链接等筛选条件。
    /// - `offset`: 跳过的条数，由页码乘页大小得出。
    /// - `limit`: 本页最多返回的条数。
    ///
    /// # 返回
    /// `Ok(Vec<ClipboardItem>)` 为当前页实体列表（可能为空）；`Err` 为查询失败信息。
    fn page(&self, filter: &HistoryFilter, offset: i64, limit: i64) -> Result<Vec<ClipboardItem>, String> {
        let cache_key = PageCacheKey {
            keyword: filter.keyword.clone(),
            kind: filter.kind.map(ContentKind::as_str),
            url_only: filter.url_only,
            limit,
            tag: filter.tag.clone(),
        };
        // 只缓存首页：返回历史页、切换筛选时最常命中，缩略图内存占用可控
        if offset == 0
            && let Ok(cache) = self.cache.lock()
            && let Some(cached) = cache.pages.get(&cache_key)
        {
            return Ok(cached.clone());
        }
        let mut conn = self.lock_conn()?;
        let mut query = clipboard_items::table.select(ClipboardRow::as_select()).into_boxed();
        if let Some(keyword) = &filter.keyword {
            if let Some(match_query) = self.fts_match_query(keyword) {
                // 3 字符以上走 FTS5 trigram；参数绑定避免拼 SQL
                query = query.filter(
                    diesel::dsl::sql::<Bool>(
                        "clipboard_items.id IN (SELECT rowid FROM clipboard_fts WHERE clipboard_fts MATCH ",
                    )
                    .bind::<Text, _>(match_query)
                    .sql(")"),
                );
            } else {
                query = query.filter(clipboard_items::content.like(format!("%{keyword}%")));
            }
        }
        if let Some(kind) = filter.kind {
            query = query.filter(clipboard_items::kind.eq(kind.as_str()));
        }
        if filter.url_only {
            query = query.filter(clipboard_items::is_url.eq(true));
        }
        if let Some(tag) = &filter.tag {
            // 标签按名称筛选；参数绑定避免拼 SQL，子查询走 idx_item_tags_tag 索引
            query = query.filter(
                diesel::dsl::sql::<Bool>(
                    "clipboard_items.id IN (SELECT item_tags.item_id FROM item_tags INNER JOIN tags ON tags.id = item_tags.tag_id WHERE tags.name = ",
                )
                .bind::<Text, _>(tag)
                .sql(")"),
            );
        }
        let rows: Vec<ClipboardRow> = query
            .order((
                clipboard_items::pinned.desc(),
                clipboard_items::sort_order.asc(),
                clipboard_items::created_at.desc(),
            ))
            .offset(offset)
            .limit(limit)
            .load(&mut *conn)
            .map_err(|e| format!("分页查询失败: {e}"))?;
        let items = self.hydrate_all(&mut conn, rows);
        drop(conn);
        if offset == 0
            && let Ok(mut cache) = self.cache.lock()
        {
            if cache.pages.len() >= PAGE_CACHE_LIMIT {
                cache.pages.clear();
            }
            cache.pages.insert(cache_key, items.clone());
        }
        Ok(items)
    }

    /// 按与 `page` 相同的筛选条件统计历史总条数，供前端计算总页数。
    ///
    /// # 参数
    /// - `filter`: 关键词、类型、仅链接等筛选条件。
    ///
    /// # 返回
    /// `Ok(count)` 为匹配条数；`Err` 为统计失败信息。
    fn count(&self, filter: &HistoryFilter) -> Result<i64, String> {
        let cache_key = CountCacheKey {
            keyword: filter.keyword.clone(),
            kind: filter.kind.map(ContentKind::as_str),
            url_only: filter.url_only,
            tag: filter.tag.clone(),
        };
        if let Ok(cache) = self.cache.lock()
            && let Some(&cached) = cache.counts.get(&cache_key)
        {
            return Ok(cached);
        }
        let mut conn = self.lock_conn()?;
        let mut query = clipboard_items::table.select(diesel::dsl::count_star()).into_boxed();
        if let Some(keyword) = &filter.keyword {
            if let Some(match_query) = self.fts_match_query(keyword) {
                query = query.filter(
                    diesel::dsl::sql::<Bool>(
                        "clipboard_items.id IN (SELECT rowid FROM clipboard_fts WHERE clipboard_fts MATCH ",
                    )
                    .bind::<Text, _>(match_query)
                    .sql(")"),
                );
            } else {
                query = query.filter(clipboard_items::content.like(format!("%{keyword}%")));
            }
        }
        if let Some(kind) = filter.kind {
            query = query.filter(clipboard_items::kind.eq(kind.as_str()));
        }
        if filter.url_only {
            query = query.filter(clipboard_items::is_url.eq(true));
        }
        if let Some(tag) = &filter.tag {
            // 标签按名称筛选；参数绑定避免拼 SQL，子查询走 idx_item_tags_tag 索引
            query = query.filter(
                diesel::dsl::sql::<Bool>(
                    "clipboard_items.id IN (SELECT item_tags.item_id FROM item_tags INNER JOIN tags ON tags.id = item_tags.tag_id WHERE tags.name = ",
                )
                .bind::<Text, _>(tag)
                .sql(")"),
            );
        }
        let count: i64 = query.get_result(&mut *conn).map_err(|e| format!("统计历史失败: {e}"))?;
        drop(conn);
        if let Ok(mut cache) = self.cache.lock() {
            if cache.counts.len() >= COUNT_CACHE_LIMIT {
                cache.counts.clear();
            }
            cache.counts.insert(cache_key, count);
        }
        Ok(count)
    }

    /// 读取最近若干条指纹，供捕获端构建短期去重窗口。
    ///
    /// # 参数
    /// - `limit`: 最多读取的指纹条数，按与列表一致的排序取前 N 条。
    ///
    /// # 返回
    /// `Ok(Vec<String>)` 为指纹列表；`Err` 为读取失败信息。
    fn fingerprints(&self, limit: i64) -> Result<Vec<String>, String> {
        let mut conn = self.lock_conn()?;
        clipboard_items::table
            .select(clipboard_items::fingerprint)
            .order((
                clipboard_items::pinned.desc(),
                clipboard_items::sort_order.asc(),
                clipboard_items::created_at.desc(),
            ))
            .limit(limit)
            .load(&mut *conn)
            .map_err(|e| format!("读取指纹失败: {e}"))
    }

    /// 按指纹判重：捕获时跳过库中已有的内容，避免同一条目反复入库。
    ///
    /// # 参数
    /// - `fingerprint`: 待检查的内容指纹。
    ///
    /// # 返回
    /// `Ok(true)` 表示库中已有该指纹；`Ok(false)` 表示不存在；`Err` 为查询失败信息。
    fn exists_by_fingerprint(&self, fingerprint: &str) -> Result<bool, String> {
        let mut conn = self.lock_conn()?;
        let hit: Option<i32> = clipboard_items::table
            .filter(clipboard_items::fingerprint.eq(fingerprint))
            .select(clipboard_items::id)
            .first(&mut *conn)
            .optional()
            .map_err(|e| format!("查询指纹失败: {e}"))?;
        Ok(hit.is_some())
    }

    /// 按指纹查最近一条：导入备份时据此跳过与现有历史重复的条目。
    ///
    /// # 参数
    /// - `fingerprint`: 待查找的内容指纹。
    ///
    /// # 返回
    /// `Ok(Some(item))` 为时间最新的匹配条目；`Ok(None)` 表示未命中；`Err` 为查询失败信息。
    fn find_by_fingerprint(&self, fingerprint: &str) -> Result<Option<ClipboardItem>, String> {
        let mut conn = self.lock_conn()?;
        let row: Option<ClipboardRow> = clipboard_items::table
            .filter(clipboard_items::fingerprint.eq(fingerprint))
            .order(clipboard_items::created_at.desc())
            .select(ClipboardRow::as_select())
            .first(&mut *conn)
            .optional()
            .map_err(|e| format!("查询指纹失败: {e}"))?;
        Ok(row.map(|row| self.hydrate(&mut conn, row)))
    }

    /// 重复捕获：把最新一条同指纹条目的时间戳与排序值刷新到当前时刻。
    /// 排序键是 (pinned DESC, sort_order ASC, created_at DESC)，插入时
    /// sort_order = -created_at，因此两者必须同步更新才能真正移到最前。
    ///
    /// # 参数
    /// - `fingerprint`: 待查找的内容指纹
    /// - `now`: 本次捕获的 Unix 毫秒时间戳
    ///
    /// # 返回
    /// 命中并更新后返回该实体；未命中返回 `None`；写库失败返回错误信息。
    fn touch_by_fingerprint(&self, fingerprint: &str, now: i64) -> Result<Option<ClipboardItem>, String> {
        let mut conn = self.lock_conn()?;
        let row: Option<ClipboardRow> = clipboard_items::table
            .filter(clipboard_items::fingerprint.eq(fingerprint))
            .order(clipboard_items::created_at.desc())
            .select(ClipboardRow::as_select())
            .first(&mut *conn)
            .optional()
            .map_err(|e| format!("查询指纹失败: {e}"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        Self::touch_row(&mut conn, row.id, now).map_err(|e| format!("刷新条目时间失败: {e}"))?;
        self.invalidate_query_cache();
        // 更新后重新读出，保证返回的时间戳与排序值是最新的
        let refreshed: ClipboardRow = clipboard_items::table
            .find(row.id)
            .select(ClipboardRow::as_select())
            .first(&mut *conn)
            .map_err(|e| format!("回读条目失败: {e}"))?;
        Ok(Some(self.hydrate(&mut conn, refreshed)))
    }

    /// 按主键刷新时间戳与排序值（粘贴后移到最前）。
    ///
    /// # 参数
    /// - `id`: 条目主键
    /// - `now`: 当前 Unix 毫秒时间戳
    ///
    /// # 返回
    /// 刷新成功返回 `Ok(())`；写库失败返回错误信息。
    fn touch_item(&self, id: i64, now: i64) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        Self::touch_row(&mut conn, id as i32, now).map_err(|e| format!("刷新条目时间失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(())
    }

    /// 更新条目的置顶状态。
    /// 置顶时把排序值插到所有已置顶条目前面，保证最近置顶的排在最前；
    /// 取消置顶时恢复按创建时间推导的排序值，回到未置顶区的正常位置。
    ///
    /// # 参数
    /// - `id`: 条目主键。
    /// - `pinned`: `true` 置顶，`false` 取消置顶。
    ///
    /// # 返回
    /// `Ok(())` 表示更新成功（即使 id 不存在也不报错）；`Err` 为更新失败信息。
    fn set_pinned(&self, id: i64, pinned: bool) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        if pinned {
            let min_pinned: Option<i64> = clipboard_items::table
                .filter(clipboard_items::pinned.eq(true))
                .filter(clipboard_items::id.ne(id as i32))
                .select(diesel::dsl::min(clipboard_items::sort_order))
                .first(&mut *conn)
                .map_err(|e| format!("读取置顶排序值失败: {e}"))?;
            let min_all: Option<i64> = clipboard_items::table
                .select(diesel::dsl::min(clipboard_items::sort_order))
                .first(&mut *conn)
                .map_err(|e| format!("读取最小排序值失败: {e}"))?;
            let sort_order = min_pinned.or(min_all).unwrap_or(0) - 1;
            diesel::update(clipboard_items::table.find(id as i32))
                .set((
                    clipboard_items::pinned.eq(true),
                    clipboard_items::sort_order.eq(sort_order),
                ))
                .execute(&mut *conn)
                .map_err(|e| format!("更新置顶失败: {e}"))?;
        } else {
            // 取消置顶：恢复为按创建时间推导的排序值，回到未置顶区的正常位置
            let created_at: Option<i64> = clipboard_items::table
                .find(id as i32)
                .select(clipboard_items::created_at)
                .first(&mut *conn)
                .optional()
                .map_err(|e| format!("读取条目创建时间失败: {e}"))?;
            diesel::update(clipboard_items::table.find(id as i32))
                .set((
                    clipboard_items::pinned.eq(false),
                    clipboard_items::sort_order.eq(created_at.map_or(0, |value| -value)),
                ))
                .execute(&mut *conn)
                .map_err(|e| format!("更新置顶失败: {e}"))?;
        }
        self.invalidate_query_cache();
        Ok(())
    }

    /// 在事务中删除单条历史及其图片记录，保证无孤儿图片。
    ///
    /// # 参数
    /// - `id`: 待删除条目主键。
    ///
    /// # 返回
    /// `Ok(())` 表示删除完成；`Err` 为事务失败信息。
    fn delete(&self, id: i64) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        conn.transaction(|conn| {
            diesel::delete(clipboard_images::table.filter(clipboard_images::item_id.eq(id as i32))).execute(conn)?;
            diesel::delete(item_tags::table.filter(item_tags::item_id.eq(id as i32))).execute(conn)?;
            diesel::delete(clipboard_items::table.find(id as i32)).execute(conn)?;
            Ok::<(), diesel::result::Error>(())
        })
        .map_err(|e| format!("删除条目失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(())
    }

    /// 按给定顺序重写排序值，实现拖拽重排；在事务中逐条更新。
    ///
    /// # 参数
    /// - `ordered_ids`: 按期望展示顺序排列的条目主键列表，索引即新排序值。
    ///
    /// # 返回
    /// `Ok(())` 表示重排成功；`Err` 为事务失败信息。
    fn reorder(&self, ordered_ids: &[i64]) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        conn.transaction(|conn| {
            for (index, id) in ordered_ids.iter().enumerate() {
                diesel::update(clipboard_items::table.find(*id as i32))
                    .set(clipboard_items::sort_order.eq(index as i64))
                    .execute(conn)?;
            }
            Ok::<(), diesel::result::Error>(())
        })
        .map_err(|e| format!("重排失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(())
    }

    /// 清空全部历史与图片，先删图片再删条目并置于同一事务。
    ///
    /// # 返回
    /// `Ok(())` 表示清空成功；`Err` 为事务失败信息。
    fn clear(&self) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        conn.transaction(|conn| {
            diesel::delete(clipboard_images::table).execute(conn)?;
            diesel::delete(item_tags::table).execute(conn)?;
            diesel::delete(clipboard_items::table).execute(conn)?;
            // 清空历史不删标签定义：用户自建的标签保留，下次复制仍可复用
            Ok::<(), diesel::result::Error>(())
        })
        .map_err(|e| format!("清空历史失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(())
    }

    /// 裁剪历史至指定条数：按列表排序取超出部分，分批删除条目及其图片；
    /// 每批最多 `TRIM_BATCH` 条，调小上限时循环删完，不把全表 id 拉进内存。
    ///
    /// # 参数
    /// - `limit`: 保留的最大条数；小于等于 0 时直接跳过。
    ///
    /// # 返回
    /// `Ok(())` 表示裁剪完成；`Err` 为读取或删除失败信息。
    fn trim_to(&self, limit: i64) -> Result<(), String> {
        if limit <= 0 {
            return Ok(());
        }
        let mut conn = self.lock_conn()?;
        // 只取超出上限的一小批 id（新插入后通常只有 1 条），
        // 不再把全表 id 拉进内存排序；调小上限时循环分批删完。
        loop {
            let stale: Vec<i32> = clipboard_items::table
                .order((
                    clipboard_items::pinned.desc(),
                    clipboard_items::sort_order.asc(),
                    clipboard_items::created_at.desc(),
                ))
                .select(clipboard_items::id)
                .offset(limit)
                .limit(TRIM_BATCH)
                .load(&mut *conn)
                .map_err(|e| format!("读取待裁剪条目失败: {e}"))?;
            if stale.is_empty() {
                return Ok(());
            }
            let removed = stale.len();
            conn.transaction(|conn| {
                diesel::delete(clipboard_images::table.filter(clipboard_images::item_id.eq_any(&stale)))
                    .execute(conn)?;
                diesel::delete(item_tags::table.filter(item_tags::item_id.eq_any(&stale))).execute(conn)?;
                diesel::delete(clipboard_items::table.filter(clipboard_items::id.eq_any(&stale))).execute(conn)?;
                Ok::<(), diesel::result::Error>(())
            })
            .map_err(|e| format!("裁剪历史失败: {e}"))?;
            self.invalidate_query_cache();
            // 本批没取满说明已经到底，避免多查一次
            if removed < usize::try_from(TRIM_BATCH).unwrap_or(usize::MAX) {
                return Ok(());
            }
        }
    }

    /// 列出全部标签，按名称升序，并统计各自挂了多少条目。
    fn list_tags(&self) -> Result<Vec<Tag>, String> {
        let mut conn = self.lock_conn()?;
        // 相关子查询统计每条标签的使用数；标签量小，无需 join + group
        let rows: Vec<(TagRow, i64)> = tags::table
            .select((
                TagRow::as_select(),
                diesel::dsl::sql::<diesel::sql_types::BigInt>(
                    "(SELECT COUNT(*) FROM item_tags WHERE item_tags.tag_id = tags.id)",
                ),
            ))
            .order(tags::name.asc())
            .load(&mut *conn)
            .map_err(|e| format!("读取标签失败: {e}"))?;
        Ok(rows
            .into_iter()
            .map(|(row, count)| Tag {
                id: i64::from(row.id),
                name: row.name,
                color: row.color,
                item_count: count,
            })
            .collect())
    }

    /// 新建标签；同名返回既有标签（幂等）。
    fn create_tag(&self, name: &str, color: Option<&str>) -> Result<Tag, String> {
        let mut conn = self.lock_conn()?;
        let existing: Option<TagRow> = tags::table
            .filter(tags::name.eq(name))
            .select(TagRow::as_select())
            .first(&mut *conn)
            .optional()
            .map_err(|e| format!("查询标签失败: {e}"))?;
        let row = match existing {
            Some(row) => row,
            None => diesel::insert_into(tags::table)
                .values(NewTagRow {
                    name,
                    color: color.map(str::to_owned),
                    created_at: now_millis(),
                })
                .returning(TagRow::as_returning())
                .get_result(&mut *conn)
                .map_err(|e| format!("创建标签失败: {e}"))?,
        };
        Ok(Tag {
            id: i64::from(row.id),
            name: row.name,
            color: row.color,
            item_count: 0,
        })
    }

    /// 重命名标签；新名重复时由唯一约束报错。
    fn rename_tag(&self, id: i64, name: &str) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        diesel::update(tags::table.find(id as i32))
            .set(tags::name.eq(name))
            .execute(&mut *conn)
            .map_err(|e| format!("重命名标签失败（可能重名）: {e}"))?;
        // 标签名进入缓存键：改名后原键下的筛选结果需失效
        self.invalidate_query_cache();
        Ok(())
    }

    /// 删除标签及其关联（同一事务）。
    fn delete_tag(&self, id: i64) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        conn.transaction(|conn| {
            diesel::delete(item_tags::table.filter(item_tags::tag_id.eq(id as i32))).execute(conn)?;
            diesel::delete(tags::table.find(id as i32)).execute(conn)?;
            Ok::<(), diesel::result::Error>(())
        })
        .map_err(|e| format!("删除标签失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(())
    }

    /// 给条目挂标签；已存在时返回 false。
    fn add_item_tag(&self, item_id: i64, tag_id: i64) -> Result<bool, String> {
        let mut conn = self.lock_conn()?;
        let affected = diesel::insert_into(item_tags::table)
            .values(NewItemTagRow {
                item_id: item_id as i32,
                tag_id: tag_id as i32,
            })
            .on_conflict_do_nothing()
            .execute(&mut *conn)
            .map_err(|e| format!("添加条目标签失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(affected > 0)
    }

    /// 移除条目的标签。
    fn remove_item_tag(&self, item_id: i64, tag_id: i64) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        diesel::delete(
            item_tags::table
                .filter(item_tags::item_id.eq(item_id as i32))
                .filter(item_tags::tag_id.eq(tag_id as i32)),
        )
        .execute(&mut *conn)
        .map_err(|e| format!("移除条目标签失败: {e}"))?;
        self.invalidate_query_cache();
        Ok(())
    }

    /// 批量取条目标签名，复用水合层的 join 查询。
    fn tags_for_items(&self, item_ids: &[i64]) -> Result<HashMap<i64, Vec<String>>, String> {
        let mut conn = self.lock_conn()?;
        let ids: Vec<i32> = item_ids.iter().filter_map(|&id| i32::try_from(id).ok()).collect();
        Ok(Self::load_tags(&mut conn, &ids)
            .into_iter()
            .map(|(id, names)| (i64::from(id), names))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::value_object::ContentFingerprint;

    /// 生成随机的临时数据库路径，避免测试之间互相污染。
    ///
    /// # 返回
    /// 位于系统临时目录、含进程 id 与纳秒时间戳的 `.db` 文件路径。
    fn temp_db() -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("系统时间必须晚于 1970")
            .as_nanos();
        std::env::temp_dir().join(format!("raindrops-repo-{}-{nanos}.db", std::process::id()))
    }

    /// 清理测试数据库文件及其 WAL/SHM 伴随文件，忽略不存在的错误。
    ///
    /// # 参数
    /// - `path`: `temp_db()` 生成的数据库文件路径。
    ///
    /// # 返回
    /// 无返回值；所有删除失败都被静默忽略。
    fn cleanup(path: &std::path::Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }

    /// 构造一条指定内容与创建时间的文本条目，供测试控制排序。
    ///
    /// # 参数
    /// - `content`: 文本内容。
    /// - `created_at`: 人为指定的创建时间戳。
    ///
    /// # 返回
    /// 已设置时间戳的 `ClipboardItem`。
    fn text_item(content: &str, created_at: i64) -> ClipboardItem {
        let mut item = ClipboardItem::new_text(content.to_owned());
        item.created_at = created_at;
        item
    }

    /// 综合测试：分页/关键词/类型/仅链接筛选与计数、图片缩略图 data URL、
    /// 裁剪与指纹清理、重开数据库后数据保持。
    ///
    /// # 返回
    /// 无返回值；任一断言失败即测试失败。
    #[test]
    fn page_count_trim_and_thumbnails() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("建库必须成功");

        repo.insert(&text_item("alpha", 1_000)).expect("插入文本");
        repo.insert(&text_item("beta", 2_000)).expect("插入文本");
        repo.insert(&text_item("https://example.com", 3_000)).expect("插入链接");

        let all = HistoryFilter::default();
        assert_eq!(repo.count(&all).expect("统计"), 3);

        // 置顶优先，其余按时间倒序
        let page = repo.page(&all, 0, 2).expect("取页");
        assert_eq!(page.len(), 2);
        assert_eq!(page[0].content, "https://example.com");
        assert_eq!(page[1].content, "beta");

        let keyword = HistoryFilter {
            keyword: Some("alp".to_owned()),
            ..Default::default()
        };
        assert_eq!(repo.count(&keyword).expect("关键词统计"), 1);
        assert_eq!(repo.page(&keyword, 0, 10).expect("关键词取页")[0].content, "alpha");

        let url_only = HistoryFilter {
            url_only: true,
            ..Default::default()
        };
        assert_eq!(repo.count(&url_only).expect("链接统计"), 1);

        // 图片条目：列表只读缩略图，返回的 data URL 必须可用
        let rgba = image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(rgba.clone())
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("编码 PNG");
        let fingerprint = ContentFingerprint::from_image_pixels(rgba.as_raw());
        let mut image_item = ClipboardItem::new_image(
            &fingerprint,
            ImageMeta {
                width: 2,
                height: 2,
                thumbnail: String::new(),
            },
        );
        image_item.created_at = 4_000;
        let saved = repo.insert_image(&image_item, &png, &png).expect("插入图片");
        assert!(
            saved
                .image_meta
                .as_ref()
                .expect("图片元数据")
                .thumbnail
                .starts_with("data:image/png;base64,")
        );

        let page = repo.page(&all, 0, 10).expect("含图片取页");
        let image_row = page
            .iter()
            .find(|item| item.kind == ContentKind::Image)
            .expect("列表里应有图片条目");
        assert!(
            image_row
                .image_meta
                .as_ref()
                .expect("列表缩略图")
                .thumbnail
                .starts_with("data:image/png;base64,")
        );

        let images = HistoryFilter {
            kind: Some(ContentKind::Image),
            ..Default::default()
        };
        assert_eq!(repo.count(&images).expect("类型统计"), 1);

        // 裁剪：保留最新 3 条，最早的 “alpha” 被删除
        repo.trim_to(3).expect("裁剪");
        assert_eq!(repo.count(&all).expect("裁剪后统计"), 3);
        assert!(
            repo.page(&all, 0, 10)
                .expect("裁剪后取页")
                .iter()
                .all(|item| item.content != "alpha")
        );
        assert!(
            !repo
                .exists_by_fingerprint(ContentFingerprint::new("alpha").as_str())
                .expect("裁剪后指纹应消失")
        );

        // 重新打开同一文件：迁移不应重复执行，数据保持完整
        drop(repo);
        let repo = SqliteClipboardRepository::open(&path).expect("重开数据库");
        assert_eq!(repo.count(&all).expect("重开统计"), 3);

        cleanup(&path);
    }

    /// 验证调小保留上限时裁剪能跨多批删除，最终只留最新的 5 条。
    ///
    /// # 返回
    /// 无返回值；任一断言失败即测试失败。
    #[test]
    fn trim_to_shrinks_in_batches() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("建库必须成功");
        // 超过单批上限，验证调小保留条数时能分批删干净
        for index in 0..210 {
            repo.insert(&text_item(&format!("item-{index}"), 1_000 + index))
                .expect("插入文本");
        }
        repo.trim_to(5).expect("批量裁剪");
        let filter = HistoryFilter::default();
        assert_eq!(repo.count(&filter).expect("统计"), 5);
        // 保留的应是最新的 5 条
        let page = repo.page(&filter, 0, 10).expect("取页");
        assert_eq!(page.first().expect("至少一条").content, "item-209");
        cleanup(&path);
    }

    /// 验证 FTS5 子串检索、短词 LIKE 回退，以及写操作后查询缓存失效。
    ///
    /// # 返回
    /// 无返回值；任一断言失败即测试失败。
    #[test]
    fn search_fts_cache_and_invalidation() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("建库必须成功");

        let alpha = repo.insert(&text_item("alpha", 1_000)).expect("插入文本");
        repo.insert(&text_item("alphabet", 2_000)).expect("插入文本");
        repo.insert(&text_item("剪贴板历史记录", 3_000)).expect("插入中文");

        // 3 字符以上走 FTS trigram，支持中间子串
        let fts = HistoryFilter {
            keyword: Some("lph".to_owned()),
            ..Default::default()
        };
        assert_eq!(repo.count(&fts).expect("FTS 统计"), 2);
        assert_eq!(repo.page(&fts, 0, 10).expect("FTS 取页").len(), 2);

        // 中文子串同样可命中
        let chinese = HistoryFilter {
            keyword: Some("贴板历".to_owned()),
            ..Default::default()
        };
        assert_eq!(repo.count(&chinese).expect("中文 FTS 统计"), 1);

        // 不足 3 字符回退 LIKE，保持原先的子串语义
        let short = HistoryFilter {
            keyword: Some("al".to_owned()),
            ..Default::default()
        };
        assert_eq!(repo.count(&short).expect("短词统计"), 2);

        // 上面的查询已进入缓存；删除后缓存与 FTS 索引都必须立即更新
        assert_eq!(repo.count(&fts).expect("缓存统计"), 2);
        repo.delete(alpha.id).expect("删除文本");
        assert_eq!(repo.count(&fts).expect("删除后统计"), 1);
        assert_eq!(repo.page(&fts, 0, 10).expect("删除后取页")[0].content, "alphabet");

        cleanup(&path);
    }

    /// 验证从旧版本升级时会为已有历史重建 FTS 索引。
    ///
    /// # 返回
    /// 无返回值；任一断言失败即测试失败。
    #[test]
    fn fts_rebuilds_when_upgrading_old_database() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("建库必须成功");
        repo.insert(&text_item("alpha", 1_000)).expect("插入文本");
        {
            let mut conn = repo.conn.lock().expect("连接锁");
            for sql in [
                "DROP TRIGGER IF EXISTS clipboard_items_ai",
                "DROP TRIGGER IF EXISTS clipboard_items_ad",
                "DROP TRIGGER IF EXISTS clipboard_items_au",
                "DROP TABLE IF EXISTS clipboard_fts",
                "PRAGMA user_version = 3",
            ] {
                diesel::sql_query(sql).execute(&mut *conn).expect("模拟旧库");
            }
        }
        drop(repo);

        // 重开触发 create_fts + version<4 的 rebuild，搜索应重新命中旧数据
        let repo = SqliteClipboardRepository::open(&path).expect("升级数据库");
        let filter = HistoryFilter {
            keyword: Some("lph".to_owned()),
            ..Default::default()
        };
        assert_eq!(repo.count(&filter).expect("升级后 FTS 统计"), 1);

        cleanup(&path);
    }

    /// 标签全链路：创建幂等、打标、按标签筛选、条目携带标签、改名/删除与关联清理。
    #[test]
    fn tags_crud_association_and_filter() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("打开数据库");

        let a = repo.insert(&text_item("alpha", 1_000)).expect("插入 alpha");
        let b = repo.insert(&text_item("beta", 2_000)).expect("插入 beta");

        // 同名创建幂等，颜色在既有标签上不被覆盖
        let work = repo.create_tag("工作", Some("#ff0000")).expect("创建标签");
        let again = repo.create_tag("工作", Some("#00ff00")).expect("同名再建");
        assert_eq!(work.id, again.id);
        assert_eq!(again.color.as_deref(), Some("#ff0000"));
        let urgent = repo.create_tag("紧急", None).expect("创建第二标签");

        // 打标：首次为 true，重复为 false
        assert!(repo.add_item_tag(a.id, work.id).expect("打标"));
        assert!(!repo.add_item_tag(a.id, work.id).expect("重复打标"));
        repo.add_item_tag(b.id, urgent.id).expect("打第二标");

        // 水合：条目读取与列表查询都要带上标签名
        let loaded = repo.get_by_id(a.id).expect("读取").expect("条目存在");
        assert_eq!(loaded.tags, vec!["工作"]);
        let all = HistoryFilter::default();
        let page = repo.page(&all, 0, 10).expect("取页");
        assert_eq!(page[0].tags, vec!["紧急"]);
        assert_eq!(page[1].tags, vec!["工作"]);

        // 标签统计与按标签筛选
        let tags = repo.list_tags().expect("列出标签");
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].name, "工作");
        assert_eq!(tags[0].item_count, 1);
        let filter = HistoryFilter {
            tag: Some("紧急".to_owned()),
            ..Default::default()
        };
        assert_eq!(repo.count(&filter).expect("按标签统计"), 1);
        assert_eq!(repo.page(&filter, 0, 10).expect("按标签取页")[0].content, "beta");

        // 改名后筛选应按新名生效；清缓存保证不命中旧键
        repo.rename_tag(urgent.id, "重要").expect("改名");
        assert_eq!(
            repo.count(&HistoryFilter {
                tag: Some("重要".to_owned()),
                ..Default::default()
            })
            .expect("改名后统计"),
            1
        );

        // 删除标签同时清掉关联，条目仍在且不再带标签
        repo.delete_tag(work.id).expect("删除标签");
        let after = repo.get_by_id(a.id).expect("读取").expect("条目存在");
        assert!(after.tags.is_empty());
        assert_eq!(repo.list_tags().expect("剩余标签").len(), 1);

        // 删除条目时关联也被清理
        repo.delete(b.id).expect("删除条目");
        let remaining = repo.list_tags().expect("剩余标签");
        assert_eq!(remaining[0].item_count, 0);

        cleanup(&path);
    }

    /// 重复捕获命中后刷新时间戳与排序值，条目应回到列表最前，
    /// 且返回的是更新后的实体（供上层通知前端）。
    #[test]
    fn touch_by_fingerprint_moves_item_to_front() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("打开数据库");
        let older = repo.insert(&text_item("alpha", 1_000)).expect("插入旧条目");
        repo.insert(&text_item("beta", 2_000)).expect("插入新条目");

        let all = HistoryFilter::default();
        assert_eq!(repo.page(&all, 0, 10).expect("初始取页")[0].content, "beta");

        let fingerprint = ContentFingerprint::new("alpha");
        let touched = repo
            .touch_by_fingerprint(fingerprint.as_str(), 3_000)
            .expect("刷新时间戳")
            .expect("应命中既有条目");
        assert_eq!(touched.id, older.id);
        assert_eq!(touched.created_at, 3_000);

        let page = repo.page(&all, 0, 10).expect("刷新后取页");
        assert_eq!(page[0].content, "alpha");
        assert_eq!(page[0].created_at, 3_000);
        assert_eq!(page[1].content, "beta");

        // 未命中的指纹返回 None，不改动任何条目
        let missing = ContentFingerprint::new("not-present");
        assert!(
            repo.touch_by_fingerprint(missing.as_str(), 4_000)
                .expect("未命中查询")
                .is_none()
        );

        cleanup(&path);
    }

    /// 粘贴后按主键上移：与按指纹上移共用同一更新逻辑，
    /// 但直接按 id 定位，不依赖指纹唯一性。
    #[test]
    fn touch_item_moves_to_front() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("打开数据库");
        let older = repo.insert(&text_item("first", 1_000)).expect("插入旧条目");
        repo.insert(&text_item("second", 2_000)).expect("插入新条目");

        repo.touch_item(older.id, 3_000).expect("按主键上移");

        let all = HistoryFilter::default();
        let page = repo.page(&all, 0, 10).expect("取页");
        assert_eq!(page[0].content, "first");
        assert_eq!(page[0].created_at, 3_000);
        assert_eq!(page[1].content, "second");

        cleanup(&path);
    }

    /// 备份导入的条目携带标签时，标签定义与关联一并落库。
    #[test]
    fn insert_batch_restores_item_tags() {
        let path = temp_db();
        let repo = SqliteClipboardRepository::open(&path).expect("打开数据库");
        let mut item = text_item("tagged", 1_000);
        item.tags = vec!["工作".to_owned(), "紧急".to_owned()];
        repo.insert_batch(&[ImportEntry {
            item,
            png: None,
            thumb_png: None,
        }])
        .expect("批量导入");

        let saved = repo.get_by_id(1).expect("读取").expect("条目存在");
        assert_eq!(saved.tags, vec!["工作", "紧急"]);
        assert_eq!(repo.list_tags().expect("标签").len(), 2);

        cleanup(&path);
    }
}
