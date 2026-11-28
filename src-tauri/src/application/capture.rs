//! 剪贴板捕获策略：读剪贴板、判重、落库，以及抑制本应用自身写入导致的重复捕获。
//!
//! 单独成对象而不是挂在 `AppState` 上：查询、设置、备份这些用例不需要知道捕获规则，
//! 也不应该能绕过用例直接触发捕获。

use std::collections::HashSet;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use crate::application::port::{ClipboardEntryTransformer, ClipboardPayload, ClipboardPort, ImageCodecPort};
use crate::domain::entity::{ClipboardItem, now_millis};
use crate::domain::repository::ClipboardRepository;
use crate::domain::value_object::{ContentFingerprint, ContentKind, ImageMeta};

/// 剪贴板捕获器：集中读取、判重与落库，并抑制本应用自身写入造成的重复捕获
#[derive(Clone)]
pub struct ClipboardCapture {
    /// 历史仓储：用于内容判重与落库
    repository: Arc<dyn ClipboardRepository>,
    /// 系统剪贴板端口：读取内容与写回
    clipboard: Arc<dyn ClipboardPort>,
    /// 复制前内容覆盖扩展点；默认透传
    transformer: Arc<dyn ClipboardEntryTransformer>,
    /// 图片编码端口：把像素转成 PNG 与缩略图
    image_codec: Arc<dyn ImageCodecPort>,
    /// 与 AppState 共享同一个上限，设置变更后立即生效
    max_items: Arc<AtomicI64>,
    /// 需抑制捕获的指纹集合：本应用写回的、以及用户删除的条目。
    /// 剪贴板内容变化（出现集合外的指纹）时整体清空，故不影响新内容的捕获。
    suppressed: Arc<Mutex<HashSet<String>>>,
}

impl ClipboardCapture {
    /// 构造捕获器；上限与 AppState 共享原子变量，设置变更后立即生效
    ///
    /// # 参数
    /// - `repository`: 历史仓储，用于判重与落库
    /// - `clipboard`: 系统剪贴板端口，用于读取与写回内容
    /// - `transformer`: 复制写回前的内容覆盖扩展点
    /// - `image_codec`: 图片编码端口，用于像素转 PNG 与缩略图
    /// - `max_items`: 历史条数上限的共享原子变量，与 AppState 同源
    ///
    /// # 返回
    /// 初始化完成的捕获器，抑制集合初始为空。
    pub fn new(
        repository: Arc<dyn ClipboardRepository>,
        clipboard: Arc<dyn ClipboardPort>,
        transformer: Arc<dyn ClipboardEntryTransformer>,
        image_codec: Arc<dyn ImageCodecPort>,
        max_items: Arc<AtomicI64>,
    ) -> Self {
        Self {
            repository,
            clipboard,
            transformer,
            image_codec,
            max_items,
            suppressed: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// 启动时抑制当前剪贴板内容：避免旧的剪贴板内容在启动后被轮询反复插入
    ///
    /// # 返回
    /// 无返回值；当前剪贴板有文本或图片时登记其指纹，否则不做操作。
    pub fn suppress_current(&self) {
        let fingerprint = if let Some(text) = self.clipboard.read_text() {
            Some(ContentFingerprint::new(&text).as_str().to_owned())
        } else if let Some(image) = self.clipboard.read_image_pixels() {
            Some(ContentFingerprint::from_image_pixels(&image.pixels).as_str().to_owned())
        } else {
            None
        };
        if let Some(fingerprint) = fingerprint {
            self.suppress(&fingerprint);
            log::debug!("已抑制启动时已有的剪贴板内容");
        } else {
            log::debug!("启动时剪贴板没有可捕获的内容");
        }
    }

    /// 捕获当前剪贴板内容（文本优先，其次图片）并落库
    ///
    /// # 返回
    /// 成功时返回新落库的条目；内容为空、被抑制或重复时返回 `None`；读取/落库失败返回错误信息。
    pub fn capture(&self) -> Result<Option<ClipboardItem>, String> {
        if let Some(text) = self.clipboard.read_text() {
            return self.capture_text(text);
        }
        let Some(raw) = self.clipboard.read_image_pixels() else {
            return Ok(None);
        };
        // 先判重，重复图片不再做 PNG / 缩略图 / base64 编码
        let fingerprint = ContentFingerprint::from_image_pixels(&raw.pixels);
        if self.should_ignore(&fingerprint) {
            return Ok(None);
        }
        // 重复内容不再落库，但刷新既有条目的时间戳，使其回到列表最前；
        // 返回该条目让上层触发变更通知，前端列表才能立即看到顺序变化。
        if let Some(existing) = self
            .repository
            .touch_by_fingerprint(fingerprint.as_str(), now_millis())?
        {
            log::debug!("图片内容重复，已把条目 id={} 移到最前", existing.id);
            return Ok(Some(existing));
        }
        let image = self.image_codec.encode_pixels(raw)?;
        let meta = ImageMeta {
            width: image.width,
            height: image.height,
            thumbnail: image.thumbnail,
        };
        let meta_info = self.clipboard.read_meta();
        let mut item = ClipboardItem::new_image(&fingerprint, meta);
        item.source_app = meta_info.source_app;
        item.source_title = meta_info.source_title;
        item.html = meta_info.html;
        let saved = self.repository.insert_image(&item, &image.png, &image.thumb_png)?;
        self.repository.trim_to(self.max_items.load(Ordering::Relaxed))?;
        log::debug!(
            "捕获图片条目 id={}，{}x{}，PNG {} 字节",
            saved.id,
            image.width,
            image.height,
            image.png.len()
        );
        Ok(Some(saved))
    }

    /// 捕获文本内容：先判重再落库，并按共享上限裁剪历史。
    ///
    /// # 参数
    /// - `text`: 从系统剪贴板读到的文本内容
    ///
    /// # 返回
    /// 成功落库返回新条目；被抑制或指纹重复返回 `None`；仓储失败返回错误信息。
    fn capture_text(&self, text: String) -> Result<Option<ClipboardItem>, String> {
        let fingerprint = ContentFingerprint::new(&text);
        if self.should_ignore(&fingerprint) {
            return Ok(None);
        }
        // 指纹命中即视为重复：不插入新条目，改为刷新既有条目的时间戳并移到最前；
        // 返回该条目让上层通知前端刷新列表。
        if let Some(existing) = self
            .repository
            .touch_by_fingerprint(fingerprint.as_str(), now_millis())?
        {
            log::debug!("文本内容重复，已把条目 id={} 移到最前", existing.id);
            return Ok(Some(existing));
        }
        let meta_info = self.clipboard.read_meta();
        let mut item = ClipboardItem::new_text(text);
        item.source_app = meta_info.source_app;
        item.source_title = meta_info.source_title;
        item.html = meta_info.html;
        let saved = self.repository.insert(&item)?;
        self.repository.trim_to(self.max_items.load(Ordering::Relaxed))?;
        log::debug!(
            "捕获文本条目 id={}，长度 {} 字符",
            saved.id,
            saved.content.chars().count()
        );
        Ok(Some(saved))
    }

    /// 是否应抑制本次捕获：命中被抑制指纹返回 true；
    /// 若出现集合外的指纹说明剪贴板内容已变，清空抑制集合，恢复正常捕获。
    ///
    /// # 参数
    /// - `fingerprint`: 本次待捕获内容的指纹
    ///
    /// # 返回
    /// `true` 表示命中抑制集合、应跳过；`false` 表示内容已变化、可正常捕获。
    fn should_ignore(&self, fingerprint: &ContentFingerprint) -> bool {
        let mut suppressed = self.suppressed.lock().unwrap_or_else(|poisoned| {
            log::warn!("剪贴板抑制集合锁已中毒，继续使用内部数据");
            poisoned.into_inner()
        });
        if suppressed.contains(fingerprint.as_str()) {
            return true;
        }
        if !suppressed.is_empty() {
            suppressed.clear();
        }
        false
    }

    /// 抑制指定指纹被捕获（用于自身写回、用户删除的条目）
    ///
    /// # 参数
    /// - `fingerprint`: 需要抑制的十六进制内容指纹
    ///
    /// # 返回
    /// 无返回值；指纹加入抑制集合，直到剪贴板出现新内容时才被清空。
    pub fn suppress(&self, fingerprint: &str) {
        let mut suppressed = self.suppressed.lock().unwrap_or_else(|poisoned| {
            log::warn!("剪贴板抑制集合锁已中毒，继续使用内部数据");
            poisoned.into_inner()
        });
        suppressed.insert(fingerprint.to_owned());
    }

    /// 把任意文本（如分词结果）写回剪贴板，同样抑制轮询重复捕获
    ///
    /// # 参数
    /// - `text`: 待写入的文本；为空时直接返回，不写剪贴板
    ///
    /// # 返回
    /// 写回成功返回 `Ok(())`；剪贴板写入失败返回错误信息。
    pub fn copy_text(&self, text: &str) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }
        self.suppress(ContentFingerprint::new(text).as_str());
        self.clipboard.write_text(text)?;
        if let Some(current) = self.clipboard.read_text() {
            self.suppress(ContentFingerprint::new(&current).as_str());
        }
        log::debug!("已写入派生文本到剪贴板，长度 {} 字符", text.chars().count());
        Ok(())
    }

    /// 把指定条目写回剪贴板，并抑制本次写入被监听循环重复捕获。
    /// 抑制必须在写之前设置：否则轮询可能在「写完 → 设置抑制」的窗口里抢先捕获。
    /// 写回内容先经过 `ClipboardEntryTransformer` 扩展点；返回 `Some` 时以返回值覆盖。
    ///
    /// # 参数
    /// - `item`: 待写回的历史条目；图片条目会读取原图 PNG 写入
    ///
    /// # 返回
    /// 写回成功返回 `Ok(())`；扩展点失败、图片数据缺失或剪贴板写入失败返回错误信息。
    pub fn copy_item(&self, item: &ClipboardItem) -> Result<(), String> {
        let payload = self.transformer.transform(item)?;
        let overridden = payload.is_some();
        // 写前抑制：挡住写操作窗口内的轮询捕获
        self.suppress(&item.fingerprint);
        match payload {
            Some(ClipboardPayload::Text(text)) => {
                // 覆盖后的文本指纹与原条目不同，单独抑制
                self.suppress(ContentFingerprint::new(&text).as_str());
                self.clipboard.write_text(&text)?;
            }
            Some(ClipboardPayload::Image(png)) => self.clipboard.write_image(&png)?,
            None => match item.kind {
                ContentKind::Text => self.clipboard.write_text(&item.content)?,
                ContentKind::Image => {
                    let png = self
                        .repository
                        .get_image_png(item.id)?
                        .ok_or_else(|| "图片数据不存在".to_owned())?;
                    self.clipboard.write_image(&png)?;
                }
            },
        }
        // 写后读回再抑制：图片经系统剪贴板往返会被重新编码，指纹与库里原图不同，
        // 读回后的指纹才是轮询真正会算出的那个，必须一并抑制。
        let reread = if let Some(text) = self.clipboard.read_text() {
            Some(ContentFingerprint::new(&text).as_str().to_owned())
        } else if let Some(image) = self.clipboard.read_image_pixels() {
            Some(ContentFingerprint::from_image_pixels(&image.pixels).as_str().to_owned())
        } else {
            None
        };
        if let Some(fingerprint) = reread {
            self.suppress(&fingerprint);
        }
        log::debug!(
            "已把条目 id={} 写回剪贴板（{:?}{}）",
            item.id,
            item.kind,
            if overridden { "，已覆盖内容" } else { "" }
        );
        Ok(())
    }
}
