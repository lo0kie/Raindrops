//! 用例：具体业务操作流程，供 presentation 层命令调用。
//! 每个用例只做编排，规则在 domain，IO 经 AppState 注入。
//! 按聚合拆分为 clipboard / settings / paste / backup / shortcut / font。

mod backup;
mod clipboard;
mod font;
mod metrics;
mod paste;
mod settings;
mod shortcut;
mod sync;
mod system;
mod tag;

pub use backup::{export_history, import_history};
pub use clipboard::{
    OpenTarget, capture_once, clear_history, copy_text, copy_to_clipboard, count_history, delete_item, get_image_png,
    list_history_page, open_item, reorder_history, toggle_pin,
};
pub use font::list_system_fonts;
pub use metrics::{get_metric_history, get_system_metrics};
pub use paste::paste_item;
pub use settings::{get_settings, set_setting};
pub use shortcut::{WIN_V_SHORTCUT, set_toggle_shortcut};
pub use sync::{download_backup, list_backups, test_connection, upload_backup};
pub use system::{
    is_elevated, is_elevated_autostart_enabled, is_win_v_optimized, restart_as_admin, restart_explorer,
    set_elevated_autostart, set_win_v_optimized,
};
pub use tag::{add_item_tag, create_tag, delete_tag, list_tags, remove_item_tag, rename_tag};
