//! 系统字体列表用例。

use crate::application::service::AppState;

/// 读取系统字体列表
///
/// # 参数
/// - `state`: 应用共享状态，提供字体枚举端口
///
/// # 返回
/// 成功返回字体名称列表，枚举失败返回错误信息。
pub fn list_system_fonts(state: &AppState) -> Result<Vec<String>, String> {
    state.fonts.list_system_fonts()
}
