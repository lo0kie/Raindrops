//! 系统字体枚举：首次扫描后缓存，避免设置页反复读取字体目录。

use std::collections::BTreeSet;
use std::sync::OnceLock;

use crate::application::port::FontPort;

/// 系统字体枚举实现：首次扫描后缓存，避免设置页反复读取字体目录。
pub struct SystemFonts;

impl FontPort for SystemFonts {
    /// 首次扫描系统字体并按家族名排序缓存，后续调用直接返回缓存副本。
    ///
    /// # 返回
    /// `Ok(Vec<String>)` 为去重排序后的字体家族名列表；`Err` 为预留给端口的错误类型，本实现不会返回。
    fn list_system_fonts(&self) -> Result<Vec<String>, String> {
        static FONTS: OnceLock<Vec<String>> = OnceLock::new();
        Ok(FONTS
            .get_or_init(|| {
                let mut db = fontdb::Database::new();
                db.load_system_fonts();
                let mut families = BTreeSet::new();
                for face in db.faces() {
                    for (family, _) in &face.families {
                        if !family.trim().is_empty() {
                            families.insert(family.clone());
                        }
                    }
                }
                log::debug!("系统字体扫描完成，共 {} 个字体家族", families.len());
                families.into_iter().collect()
            })
            .clone())
    }
}
