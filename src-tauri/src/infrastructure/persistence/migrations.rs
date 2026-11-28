//! 建表、索引与一次性数据迁移。迁移按 user_version 只跑一次，
//! 老库图片指纹重算是 O(图片数 × 解码)，绝不能在每次启动时重做。

use std::path::Path;
use std::sync::Mutex;

use diesel::SqliteConnection;
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sql_query;

use super::{QueryCache, SqliteClipboardRepository};
use crate::domain::value_object::{ContentFingerprint, ContentKind, contains_url};
use crate::infrastructure::schema::{clipboard_images, clipboard_items};

/// 当前库结构版本
const SCHEMA_VERSION: i32 = 6;

impl SqliteClipboardRepository {
    /// 打开（或创建）数据库并执行一次性的结构迁移。
    /// 先建表再读 `user_version`，按版本只跑一次迁移（图片指纹重算代价高），最后创建索引。
    ///
    /// # 参数
    /// - `path`: SQLite 数据库文件路径，需为合法 UTF-8 路径。
    ///
    /// # 返回
    /// `Ok(Self)` 为完成迁移与索引创建、可直接使用的仓储；`Err` 为打开/建表/迁移失败信息。
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut db = SqliteConnection::establish(path.to_str().ok_or("数据库路径非法")?)
            .map_err(|e| format!("打开数据库失败: {e}"))?;

        // WAL + NORMAL：读不阻塞写，剪贴板线程落库时翻页查询不会被卡住
        if let Err(e) = sql_query("PRAGMA journal_mode = WAL").execute(&mut db) {
            log::warn!("开启 WAL 模式失败: {e}");
        }
        if let Err(e) = sql_query("PRAGMA synchronous = NORMAL").execute(&mut db) {
            log::warn!("设置 synchronous 失败: {e}");
        }
        // 常用连接参数：8MB 页缓存、临时表放内存、64MB 内存映射、写锁最多等待 5 秒
        for (sql, label) in [
            ("PRAGMA cache_size = -8192", "cache_size"),
            ("PRAGMA temp_store = MEMORY", "temp_store"),
            ("PRAGMA mmap_size = 67108864", "mmap_size"),
            ("PRAGMA busy_timeout = 5000", "busy_timeout"),
        ] {
            // batch_execute 会忽略 PRAGMA 返回的行，execute 在某些 PRAGMA 上会报错
            if let Err(e) = db.batch_execute(sql) {
                log::warn!("设置 {label} 失败: {e}");
            }
        }

        // 建表是幂等的，且新库必须先有表才能读 user_version
        Self::create_tables(&mut db)?;
        // 全文索引失败不阻塞启动：搜索会退回 LIKE
        let fts_enabled = match Self::create_fts(&mut db) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("全文索引不可用，搜索回退 LIKE: {e}");
                false
            }
        };

        let version: i32 = sql_query("PRAGMA user_version")
            .get_result::<VersionRow>(&mut db)
            .map(|row| row.user_version)
            .unwrap_or_else(|e| {
                log::warn!("读取数据库版本失败，按 0 处理: {e}");
                0
            });
        log::debug!("数据库结构版本: {version}（目标 {SCHEMA_VERSION}）");
        if version < SCHEMA_VERSION {
            log::info!("执行数据库迁移: {version} -> {SCHEMA_VERSION}");
            Self::migrate(&mut db, version, fts_enabled)?;
            if let Err(e) = sql_query(format!("PRAGMA user_version = {SCHEMA_VERSION}")).execute(&mut db) {
                log::warn!("写入数据库版本失败: {e}");
            }
        }

        // 索引与迁移解耦：新库也要建，旧库补齐后同样需要
        Self::create_indexes(&mut db)?;
        if let Err(e) = db.batch_execute("PRAGMA optimize") {
            log::debug!("PRAGMA optimize 失败（可忽略）: {e}");
        }
        log::debug!("数据库初始化完成");

        Ok(Self {
            conn: Mutex::new(db),
            cache: Mutex::new(QueryCache::default()),
            fts_enabled,
        })
    }

    /// 幂等创建 `clipboard_items`、`clipboard_images`、`app_settings` 三张表。
    ///
    /// # 参数
    /// - `db`: 已打开的 SQLite 连接，建表语句在此连接上执行。
    ///
    /// # 返回
    /// `Ok(())` 表示表结构就绪；`Err` 为建表失败信息。
    fn create_tables(db: &mut SqliteConnection) -> Result<(), String> {
        sql_query(
            "CREATE TABLE IF NOT EXISTS clipboard_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                content TEXT NOT NULL,
                kind TEXT NOT NULL,
                is_url INTEGER NOT NULL DEFAULT 0,
                fingerprint TEXT NOT NULL,
                pinned INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                source_app TEXT,
                source_title TEXT,
                html TEXT
            )",
        )
        .execute(db)
        .map_err(|e| format!("建表失败: {e}"))?;
        sql_query(
            "CREATE TABLE IF NOT EXISTS clipboard_images (
                item_id INTEGER PRIMARY KEY,
                png BLOB NOT NULL,
                thumb_png BLOB NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                FOREIGN KEY(item_id) REFERENCES clipboard_items(id) ON DELETE CASCADE
            )",
        )
        .execute(db)
        .map_err(|e| format!("建表失败: {e}"))?;
        sql_query(
            "CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
        )
        .execute(db)
        .map_err(|e| format!("建表失败: {e}"))?;
        sql_query(
            "CREATE TABLE IF NOT EXISTS tags (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                color TEXT,
                created_at INTEGER NOT NULL
            )",
        )
        .execute(db)
        .map_err(|e| format!("建表失败: {e}"))?;
        sql_query(
            "CREATE TABLE IF NOT EXISTS item_tags (
                item_id INTEGER NOT NULL,
                tag_id INTEGER NOT NULL,
                PRIMARY KEY (item_id, tag_id),
                FOREIGN KEY(item_id) REFERENCES clipboard_items(id) ON DELETE CASCADE,
                FOREIGN KEY(tag_id) REFERENCES tags(id) ON DELETE CASCADE
            )",
        )
        .execute(db)
        .map_err(|e| format!("建表失败: {e}"))?;
        Ok(())
    }

    /// 创建 FTS5 trigram 全文索引与同步触发器；任一步失败都视为不可用。
    /// 使用外部内容表，正文仍只存于 clipboard_items，索引只保存词元。
    ///
    /// # 参数
    /// - `db`: 已建好基础表的 SQLite 连接。
    ///
    /// # 返回
    /// `Ok(())` 表示索引与触发器就绪；`Err` 为创建失败信息。
    fn create_fts(db: &mut SqliteConnection) -> Result<(), String> {
        sql_query(
            "CREATE VIRTUAL TABLE IF NOT EXISTS clipboard_fts USING fts5(
                content,
                content='clipboard_items',
                content_rowid='id',
                tokenize='trigram'
            )",
        )
        .execute(db)
        .map_err(|e| format!("创建全文索引失败: {e}"))?;
        let triggers = [
            "CREATE TRIGGER IF NOT EXISTS clipboard_items_ai AFTER INSERT ON clipboard_items BEGIN
                INSERT INTO clipboard_fts(rowid, content) VALUES (new.id, new.content);
            END",
            "CREATE TRIGGER IF NOT EXISTS clipboard_items_ad AFTER DELETE ON clipboard_items BEGIN
                INSERT INTO clipboard_fts(clipboard_fts, rowid, content) VALUES ('delete', old.id, old.content);
            END",
            "CREATE TRIGGER IF NOT EXISTS clipboard_items_au AFTER UPDATE OF content ON clipboard_items BEGIN
                INSERT INTO clipboard_fts(clipboard_fts, rowid, content) VALUES ('delete', old.id, old.content);
                INSERT INTO clipboard_fts(rowid, content) VALUES (new.id, new.content);
            END",
        ];
        for trigger in triggers {
            sql_query(trigger)
                .execute(db)
                .map_err(|e| format!("创建全文同步触发器失败: {e}"))?;
        }
        Ok(())
    }

    /// 一次性迁移：老库补列、回填 URL 标记与排序值、重建图片指纹。
    /// 全部步骤都是幂等的，但重算是 O(图片数 × 解码)，所以只在版本落后时执行。
    ///
    /// # 参数
    /// - `db`: 已建表、待升级的 SQLite 连接。
    /// - `version`: 老库当前 `user_version`，据此决定跳过哪些版本段。
    /// - `fts_enabled`: 全文索引是否可用；可用时重建索引覆盖历史数据。
    ///
    /// # 返回
    /// `Ok(())` 表示迁移完成；`Err` 为关键步骤（如排序字段迁移）失败信息；非关键失败仅记日志。
    fn migrate(db: &mut SqliteConnection, version: i32, fts_enabled: bool) -> Result<(), String> {
        if version < 1 {
            // 旧库可能没有 is_url / sort_order 列；已存在时 ALTER 报错可忽略
            if let Err(e) =
                sql_query("ALTER TABLE clipboard_items ADD COLUMN is_url INTEGER NOT NULL DEFAULT 0").execute(db)
            {
                log::debug!("is_url 列已存在或添加失败（可忽略）: {e}");
            }
            if let Err(e) =
                sql_query("ALTER TABLE clipboard_items ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0").execute(db)
            {
                log::debug!("sort_order 列已存在或添加失败（可忽略）: {e}");
            }

            // 回填 URL 标记：只处理尚未标记的条目
            let url_candidates: Vec<(i32, String)> = clipboard_items::table
                .filter(clipboard_items::kind.eq(ContentKind::Text.as_str()))
                .filter(clipboard_items::is_url.eq(false))
                .select((clipboard_items::id, clipboard_items::content))
                .load(db)
                .unwrap_or_else(|e| {
                    log::warn!("读取 URL 回填候选失败: {e}");
                    Vec::new()
                });
            for (id, content) in url_candidates {
                if contains_url(&content)
                    && let Err(e) = diesel::update(clipboard_items::table.find(id))
                        .set(clipboard_items::is_url.eq(true))
                        .execute(db)
                {
                    log::warn!("回填条目 {id} 的 URL 标记失败: {e}");
                }
            }

            // 按时间倒序初始化排序值
            sql_query("UPDATE clipboard_items SET sort_order = -created_at WHERE sort_order = 0")
                .execute(db)
                .map_err(|e| format!("排序字段迁移失败: {e}"))?;
        }

        if version < 2 {
            // 旧库图片指纹基于 PNG 字节（剪贴板往返会变），改为基于解码像素的 MD5。
            // 这是全库解码，必须在启动时只跑一次。
            let image_ids: Vec<i32> = clipboard_items::table
                .filter(clipboard_items::kind.eq(ContentKind::Image.as_str()))
                .select(clipboard_items::id)
                .load(db)
                .unwrap_or_else(|e| {
                    log::warn!("读取图片指纹迁移候选失败: {e}");
                    Vec::new()
                });
            for item_id in image_ids {
                let png: Option<Vec<u8>> = clipboard_images::table
                    .find(item_id)
                    .select(clipboard_images::png)
                    .first(db)
                    .optional()
                    .unwrap_or_else(|e| {
                        log::warn!("读取图片 {item_id} 失败: {e}");
                        None
                    });
                if let Some(png) = png {
                    match crate::infrastructure::image_codec::decode_png_limited(&png) {
                        Ok(img) => {
                            let fp = ContentFingerprint::from_image_pixels(&img.to_rgba8().into_raw());
                            if let Err(e) = diesel::update(clipboard_items::table.find(item_id))
                                .set(clipboard_items::fingerprint.eq(fp.as_str()))
                                .execute(db)
                            {
                                log::warn!("更新图片 {item_id} 指纹失败: {e}");
                            }
                        }
                        Err(e) => log::warn!("图片 {item_id} 解码失败，跳过指纹迁移: {e}"),
                    }
                }
            }
        }

        if version < 3 {
            // 扩展字段：复制来源应用、来源窗口标题与富文本 HTML。
            // 旧库补列；列已存在时 ALTER 报错可忽略（与 version < 1 同模式）。
            for column in ["source_app TEXT", "source_title TEXT", "html TEXT"] {
                if let Err(e) = sql_query(format!("ALTER TABLE clipboard_items ADD COLUMN {column}")).execute(db) {
                    log::debug!("列 {column} 已存在或添加失败（可忽略）: {e}");
                }
            }
        }

        if version < 4 && fts_enabled {
            // 用 FTS5 的标准 rebuild 命令从外部内容表重建，避免逐条回填
            if let Err(e) = sql_query("INSERT INTO clipboard_fts(clipboard_fts) VALUES('rebuild')").execute(db) {
                log::warn!("重建全文索引失败，搜索可能不完整: {e}");
            }
        }

        if version < 5 {
            // 自定义标签：tags / item_tags 由幂等的 create_tables 统一建好，
            // 老库没有标签数据，无需回填；索引在 create_indexes 中补齐。
            log::debug!("标签表已就绪");
        }

        if version < 6 {
            // 主题改名为配色风格：把旧键 theme 迁到 color_style，
            // 强调色的 "跟随主题" 取值 theme 改为 style。
            // 目标键已存在时不覆盖（用户可能已在新版本改过），再删旧键。
            for sql in [
                "INSERT OR IGNORE INTO app_settings (key, value) SELECT 'color_style', value FROM app_settings WHERE key = 'theme'",
                "UPDATE app_settings SET value = 'style' WHERE key = 'accent_color' AND value = 'theme'",
                "DELETE FROM app_settings WHERE key = 'theme'",
            ] {
                if let Err(e) = sql_query(sql).execute(db) {
                    log::warn!("设置键迁移失败（可忽略）: {e}");
                }
            }
        }

        Ok(())
    }

    /// 列表排序与筛选的覆盖索引，保证翻页走索引而不是临时排序。
    /// 新库也要建，旧库补齐后同样需要；与迁移解耦。
    ///
    /// # 参数
    /// - `db`: 已完成建表与迁移的 SQLite 连接。
    ///
    /// # 返回
    /// `Ok(())` 表示索引就绪；`Err` 为索引创建失败信息。
    fn create_indexes(db: &mut SqliteConnection) -> Result<(), String> {
        sql_query("CREATE INDEX IF NOT EXISTS idx_clipboard_fingerprint ON clipboard_items (fingerprint)")
            .execute(db)
            .map_err(|e| format!("指纹索引创建失败: {e}"))?;
        // 与 ORDER BY (pinned DESC, sort_order ASC, created_at DESC) 完全对齐
        sql_query("CREATE INDEX IF NOT EXISTS idx_clipboard_order ON clipboard_items (pinned, sort_order, created_at)")
            .execute(db)
            .map_err(|e| format!("排序索引创建失败: {e}"))?;
        // 类型筛选 + 同一套排序，避免先过滤再临时排序
        sql_query(
            "CREATE INDEX IF NOT EXISTS idx_clipboard_kind_order ON clipboard_items (kind, pinned, sort_order, created_at)",
        )
        .execute(db)
        .map_err(|e| format!("类型索引创建失败: {e}"))?;
        sql_query(
            "CREATE INDEX IF NOT EXISTS idx_clipboard_url_order ON clipboard_items (is_url, pinned, sort_order, created_at)",
        )
        .execute(db)
        .map_err(|e| format!("URL 索引创建失败: {e}"))?;
        // 标签筛选与批量水合：按 tag_id 找条目、按 item_id 取标签都走索引
        sql_query("CREATE INDEX IF NOT EXISTS idx_item_tags_tag ON item_tags (tag_id, item_id)")
            .execute(db)
            .map_err(|e| format!("标签关联索引创建失败: {e}"))?;
        // 旧版本遗留的索引已被上面两个复合索引覆盖
        let _ = sql_query("DROP INDEX IF EXISTS idx_clipboard_sort").execute(db);
        let _ = sql_query("DROP INDEX IF EXISTS idx_clipboard_kind").execute(db);
        Ok(())
    }
}

/// `PRAGMA user_version` 的查询结果
#[derive(QueryableByName)]
struct VersionRow {
    /// `PRAGMA user_version` 读出的库结构版本号。
    #[diesel(sql_type = diesel::sql_types::Integer)]
    user_version: i32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::repository::SettingsRepository;

    /// 旧库的主题键与强调色取值应在升级时迁到新命名，用户选中的风格不丢失。
    #[test]
    fn theme_keys_migrate_to_color_style() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("系统时间必须晚于 1970")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("raindrops-migrate-style-{}-{nanos}.db", std::process::id()));

        // 造一个旧库：建表 + 写入旧设置 + 标记版本 5
        {
            let mut db = SqliteConnection::establish(path.to_str().expect("路径合法")).expect("打开旧库");
            SqliteClipboardRepository::create_tables(&mut db).expect("建表");
            for (key, value) in [("theme", "nord"), ("accent_color", "theme")] {
                sql_query(format!(
                    "INSERT INTO app_settings (key, value) VALUES ('{key}', '{value}')"
                ))
                .execute(&mut db)
                .expect("写入旧设置");
            }
            sql_query("PRAGMA user_version = 5")
                .execute(&mut db)
                .expect("标记旧版本");
        }

        let repo = SqliteClipboardRepository::open(&path).expect("升级数据库");
        let settings = repo.get_all().expect("读取设置");
        assert_eq!(settings.get("color_style").map(String::as_str), Some("nord"));
        assert_eq!(settings.get("accent_color").map(String::as_str), Some("style"));
        assert!(!settings.contains_key("theme"));

        drop(repo);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }
}
