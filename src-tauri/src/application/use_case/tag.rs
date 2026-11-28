//! 自定义标签用例：标签的增删改查与条目打标编排。
//! 规则（名称/颜色校验）在此层，IO 经仓储端口注入。

use crate::application::service::AppState;
use crate::domain::entity::Tag;

/// 标签名最大字符数，防止前端传入超长串污染列表
const MAX_NAME_CHARS: usize = 32;

/// 校验并规范化标签名：去首尾空白、非空、长度上限。
///
/// # 参数
/// - `name`: 原始标签名
///
/// # 返回
/// 规范化后的名称；非法时返回错误信息。
fn normalize_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("标签名不能为空".to_owned());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("标签名最多 {MAX_NAME_CHARS} 个字符"));
    }
    Ok(name.to_owned())
}

/// 校验并规范化颜色：空视为不设色，否则必须是 `#rrggbb`（统一小写）。
///
/// # 参数
/// - `color`: 原始颜色串，可为 None
///
/// # 返回
/// 规范化后的颜色；格式非法时返回错误信息。
fn normalize_color(color: Option<&str>) -> Result<Option<String>, String> {
    let Some(color) = color else {
        return Ok(None);
    };
    let color = color.trim();
    if color.is_empty() {
        return Ok(None);
    }
    let valid = color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if !valid {
        return Err("标签颜色须为 #rrggbb 格式".to_owned());
    }
    Ok(Some(color.to_ascii_lowercase()))
}

/// 列出全部标签（带各自条目数）。
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储
///
/// # 返回
/// 按名称升序的标签列表；查询失败返回错误信息。
pub fn list_tags(state: &AppState) -> Result<Vec<Tag>, String> {
    state.repository.list_tags()
}

/// 新建标签；同名直接返回既有标签，不报错。
///
/// # 参数
/// - `state`: 应用共享状态
/// - `name`: 标签名
/// - `color`: 可选颜色（`#rrggbb`）
///
/// # 返回
/// 创建或既有的标签实体；校验或写库失败返回错误信息。
pub fn create_tag(state: &AppState, name: &str, color: Option<&str>) -> Result<Tag, String> {
    let name = normalize_name(name)?;
    let color = normalize_color(color)?;
    state.repository.create_tag(&name, color.as_deref())
}

/// 重命名标签。
///
/// # 参数
/// - `state`: 应用共享状态
/// - `id`: 标签主键
/// - `name`: 新名称
///
/// # 返回
/// 成功返回 `Ok(())`；校验失败、重名或写库失败返回错误信息。
pub fn rename_tag(state: &AppState, id: i64, name: &str) -> Result<(), String> {
    let name = normalize_name(name)?;
    state.repository.rename_tag(id, &name)
}

/// 删除标签及其与条目的全部关联。
///
/// # 参数
/// - `state`: 应用共享状态
/// - `id`: 标签主键
///
/// # 返回
/// 成功返回 `Ok(())`；写库失败返回错误信息。
pub fn delete_tag(state: &AppState, id: i64) -> Result<(), String> {
    state.repository.delete_tag(id)
}

/// 给条目挂标签。
///
/// # 参数
/// - `state`: 应用共享状态
/// - `item_id`: 条目主键
/// - `tag_id`: 标签主键
///
/// # 返回
/// `Ok(true)` 表示新建关联，`Ok(false)` 表示已存在；写库失败返回错误信息。
pub fn add_item_tag(state: &AppState, item_id: i64, tag_id: i64) -> Result<bool, String> {
    state.repository.add_item_tag(item_id, tag_id)
}

/// 移除条目的标签。
///
/// # 参数
/// - `state`: 应用共享状态
/// - `item_id`: 条目主键
/// - `tag_id`: 标签主键
///
/// # 返回
/// 成功返回 `Ok(())`；写库失败返回错误信息。
pub fn remove_item_tag(state: &AppState, item_id: i64, tag_id: i64) -> Result<(), String> {
    state.repository.remove_item_tag(item_id, tag_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_name_trims_and_rejects_invalid() {
        assert_eq!(normalize_name("  工作  ").unwrap(), "工作");
        assert!(normalize_name("  ").is_err());
        assert!(normalize_name(&"x".repeat(MAX_NAME_CHARS + 1)).is_err());
    }

    #[test]
    fn normalize_color_accepts_hex_only() {
        assert_eq!(normalize_color(None).unwrap(), None);
        assert_eq!(normalize_color(Some("  ")).unwrap(), None);
        assert_eq!(normalize_color(Some("#AABBCC")).unwrap(), Some("#aabbcc".to_owned()));
        assert!(normalize_color(Some("abc")).is_err());
        assert!(normalize_color(Some("#12345g")).is_err());
    }
}
