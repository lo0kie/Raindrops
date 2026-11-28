//! 设置仓储：app_settings 表的读写。

use std::collections::HashMap;

use diesel::prelude::*;

use super::SqliteClipboardRepository;
use crate::domain::repository::SettingsRepository;
use crate::infrastructure::schema::app_settings;

/// 设置行映射
#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = app_settings)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
struct SettingRow {
    /// 设置项名称，作为表主键。
    key: String,
    /// 设置项值（文本形式，由应用层解释）。
    value: String,
}

impl SettingsRepository for SqliteClipboardRepository {
    /// 读取全部设置项。
    ///
    /// # 返回
    /// `Ok(HashMap)` 为「键 → 值」映射；`Err` 为查询失败信息。
    fn get_all(&self) -> Result<HashMap<String, String>, String> {
        let mut conn = self.lock_conn()?;
        let rows: Vec<SettingRow> = app_settings::table
            .select(SettingRow::as_select())
            .load(&mut *conn)
            .map_err(|e| format!("查询设置失败: {e}"))?;
        Ok(rows.into_iter().map(|row| (row.key, row.value)).collect())
    }

    /// 读取单个设置项，供高频路径避免每次拉全表。
    ///
    /// # 参数
    /// - `key`: 设置项名称。
    ///
    /// # 返回
    /// 已持久化的值；不存在返回 `Ok(None)`；查询失败返回错误信息。
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        let mut conn = self.lock_conn()?;
        let row: Option<SettingRow> = app_settings::table
            .find(key)
            .select(SettingRow::as_select())
            .first(&mut *conn)
            .optional()
            .map_err(|e| format!("查询设置失败: {e}"))?;
        Ok(row.map(|row| row.value))
    }

    /// 保存单个设置项，键冲突时覆盖旧值（upsert）。
    ///
    /// # 参数
    /// - `key`: 设置项名称。
    /// - `value`: 要保存的文本值。
    ///
    /// # 返回
    /// `Ok(())` 表示保存成功；`Err` 为写入失败信息。
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        let mut conn = self.lock_conn()?;
        diesel::insert_into(app_settings::table)
            .values((app_settings::key.eq(key), app_settings::value.eq(value)))
            .on_conflict(app_settings::key)
            .do_update()
            .set(app_settings::value.eq(value))
            .execute(&mut *conn)
            .map_err(|e| format!("保存设置失败: {e}"))?;
        Ok(())
    }
}
