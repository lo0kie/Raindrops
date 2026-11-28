//! 仓储 trait：只定义持久化契约，实现在 infrastructure 层。
//! 领域层通过 trait 做依赖倒置，不感知具体存储。

use std::collections::HashMap;

use crate::domain::entity::{ClipboardItem, Tag};
use crate::domain::value_object::HistoryFilter;

/// 设置仓储 trait：只定义契约，实现在 infrastructure
pub trait SettingsRepository: Send + Sync {
    /// 读取全部已持久化的设置。
    ///
    /// # 返回
    /// 成功返回设置键值对，失败返回错误信息。
    fn get_all(&self) -> Result<HashMap<String, String>, String>;
    /// 读取单个设置值；未设置时返回 `None`。
    ///
    /// # 参数
    /// - `key`: 设置键
    ///
    /// # 返回
    /// 已持久化的值；不存在或查询失败分别返回 `None` / 错误信息。
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    /// 写入或更新单条设置。
    ///
    /// # 参数
    /// - `key`: 设置键
    /// - `value`: 设置值
    ///
    /// # 返回
    /// 写入成功返回 `Ok(())`，失败返回错误信息。
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
}

/// 批量导入的单条记录：条目本体 + 可选的图片数据。
/// 由 application 组装、infrastructure 在一个事务里写入。
pub struct ImportEntry {
    /// 待导入的条目本体（id 由仓储分配）
    pub item: ClipboardItem,
    /// 仅图片条目：原图 PNG
    pub png: Option<Vec<u8>>,
    /// 仅图片条目：缩略图 PNG
    pub thumb_png: Option<Vec<u8>>,
}

/// 剪贴板仓储 trait：领域层只依赖此契约，持久化实现在 infrastructure
pub trait ClipboardRepository: Send + Sync {
    /// 新增文本条目，返回分配了 id 的实体
    ///
    /// # 参数
    /// - `item`: 待插入的文本条目（id 可忽略，由仓储分配）
    ///
    /// # 返回
    /// 成功返回带新 id 的实体，失败返回错误信息。
    fn insert(&self, item: &ClipboardItem) -> Result<ClipboardItem, String>;

    /// 新增图片条目（同时持久化原图与缩略图），返回分配了 id 的实体
    ///
    /// # 参数
    /// - `item`: 待插入的图片条目
    /// - `png`: 原图 PNG 字节
    /// - `thumb_png`: 缩略图 PNG 字节
    ///
    /// # 返回
    /// 成功返回带新 id 的实体，失败返回错误信息。
    fn insert_image(&self, item: &ClipboardItem, png: &[u8], thumb_png: &[u8]) -> Result<ClipboardItem, String>;

    /// 批量导入：整批在一个事务内完成，任一失败全部回滚
    ///
    /// # 参数
    /// - `entries`: 待导入条目集合，含条目本体与可选图片数据
    ///
    /// # 返回
    /// 全部写入成功返回 `Ok(())`，任一失败返回错误信息并回滚整批。
    fn insert_batch(&self, entries: &[ImportEntry]) -> Result<(), String>;

    /// 按 id 读取单条记录
    ///
    /// # 参数
    /// - `id`: 条目主键
    ///
    /// # 返回
    /// 存在时返回条目实体，否则返回 `None`；查询失败返回错误信息。
    fn get_by_id(&self, id: i64) -> Result<Option<ClipboardItem>, String>;

    /// 读取图片原图 PNG（供复制回剪贴板）
    ///
    /// # 参数
    /// - `item_id`: 图片条目的主键
    ///
    /// # 返回
    /// 有原图时返回 PNG 字节，条目无图片返回 `None`；读取失败返回错误信息。
    fn get_image_png(&self, item_id: i64) -> Result<Option<Vec<u8>>, String>;

    /// 读取一页历史：置顶优先，其余按排序值与创建时间倒序
    ///
    /// # 参数
    /// - `filter`: 关键词/类型/链接筛选条件，与 `count` 共用
    /// - `offset`: 分页偏移量
    /// - `limit`: 本页最多返回的条数
    ///
    /// # 返回
    /// 当前页的条目列表；查询失败返回错误信息。
    fn page(&self, filter: &HistoryFilter, offset: i64, limit: i64) -> Result<Vec<ClipboardItem>, String>;

    /// 同一筛选条件下的总条数；只在首屏或筛选变化时调用
    ///
    /// # 参数
    /// - `filter`: 与 `page` 相同的筛选条件
    ///
    /// # 返回
    /// 满足条件的条目总数；查询失败返回错误信息。
    fn count(&self, filter: &HistoryFilter) -> Result<i64, String>;

    /// 全部条目的指纹（清空历史前做抑制用，避免加载正文与缩略图）
    ///
    /// # 参数
    /// - `limit`: 最多返回的指纹条数
    ///
    /// # 返回
    /// 指纹字符串列表；查询失败返回错误信息。
    fn fingerprints(&self, limit: i64) -> Result<Vec<String>, String>;

    /// 指纹是否已存在（去重判断只需要命中与否，不必把正文/缩略图读出来）
    ///
    /// # 参数
    /// - `fingerprint`: 待判重的内容指纹
    ///
    /// # 返回
    /// 已存在返回 `true`，否则返回 `false`；查询失败返回错误信息。
    fn exists_by_fingerprint(&self, fingerprint: &str) -> Result<bool, String>;

    /// 按内容指纹查找最近一条（备份导入需要整条记录）
    ///
    /// # 参数
    /// - `fingerprint`: 待查找的内容指纹
    ///
    /// # 返回
    /// 命中时返回最近的一条实体，否则返回 `None`；查询失败返回错误信息。
    fn find_by_fingerprint(&self, fingerprint: &str) -> Result<Option<ClipboardItem>, String>;

    /// 重复捕获时把既有条目的时间戳与排序值更新到当前时刻，使其回到列表最前。
    /// `created_at` 与 `sort_order` 必须同时更新：列表排序先看 sort_order，
    /// 只改时间戳不会改变位置。
    ///
    /// # 参数
    /// - `fingerprint`: 待查找的内容指纹
    /// - `now`: 本次捕获的 Unix 毫秒时间戳
    ///
    /// # 返回
    /// 命中并更新后返回该实体；未命中返回 `None`；查询或写库失败返回错误信息。
    fn touch_by_fingerprint(&self, fingerprint: &str, now: i64) -> Result<Option<ClipboardItem>, String>;

    /// 按主键刷新条目的时间戳与排序值（粘贴后移到最前）。
    ///
    /// # 参数
    /// - `id`: 条目主键
    /// - `now`: 当前 Unix 毫秒时间戳
    ///
    /// # 返回
    /// 刷新成功返回 `Ok(())`；写库失败返回错误信息。
    fn touch_item(&self, id: i64, now: i64) -> Result<(), String>;

    /// 更新置顶状态；置顶时新条目排到所有已置顶条目前面
    ///
    /// # 参数
    /// - `id`: 条目主键
    /// - `pinned`: `true` 置顶，`false` 取消置顶
    ///
    /// # 返回
    /// 更新成功返回 `Ok(())`，失败返回错误信息。
    fn set_pinned(&self, id: i64, pinned: bool) -> Result<(), String>;

    /// 删除条目
    ///
    /// # 参数
    /// - `id`: 待删除条目的主键
    ///
    /// # 返回
    /// 删除成功返回 `Ok(())`，失败返回错误信息。
    fn delete(&self, id: i64) -> Result<(), String>;

    /// 按给定 id 顺序重排（索引即 sort_order），置顶状态不变
    ///
    /// # 参数
    /// - `ordered_ids`: 期望的条目顺序，索引即新的排序值
    ///
    /// # 返回
    /// 重排成功返回 `Ok(())`，失败返回错误信息。
    fn reorder(&self, ordered_ids: &[i64]) -> Result<(), String>;

    /// 清空历史
    ///
    /// # 返回
    /// 清空成功返回 `Ok(())`，失败返回错误信息。
    fn clear(&self) -> Result<(), String>;

    /// 按保留上限裁剪历史：保留置顶优先、最近的前 limit 条
    ///
    /// # 参数
    /// - `limit`: 保留的条目数上限
    ///
    /// # 返回
    /// 裁剪成功返回 `Ok(())`，失败返回错误信息。
    fn trim_to(&self, limit: i64) -> Result<(), String>;

    /// 列出全部标签，按名称升序，带各自的条目数
    ///
    /// # 返回
    /// 标签列表；查询失败返回错误信息。
    fn list_tags(&self) -> Result<Vec<Tag>, String>;

    /// 新建标签；同名标签已存在时直接返回既有标签（幂等）
    ///
    /// # 参数
    /// - `name`: 标签名，调用方已 trim 并校验非空
    /// - `color`: 可选颜色（`#rrggbb`）
    ///
    /// # 返回
    /// 创建或既有的标签实体；写库失败返回错误信息。
    fn create_tag(&self, name: &str, color: Option<&str>) -> Result<Tag, String>;

    /// 重命名标签；新名已被其他标签占用时返回错误
    ///
    /// # 参数
    /// - `id`: 标签主键
    /// - `name`: 新名称，调用方已 trim 并校验非空
    ///
    /// # 返回
    /// 更新成功返回 `Ok(())`；标签不存在、重名或写库失败返回错误信息。
    fn rename_tag(&self, id: i64, name: &str) -> Result<(), String>;

    /// 删除标签及其与所有条目的关联（同一事务）
    ///
    /// # 参数
    /// - `id`: 标签主键
    ///
    /// # 返回
    /// 删除成功返回 `Ok(())`；写库失败返回错误信息。
    fn delete_tag(&self, id: i64) -> Result<(), String>;

    /// 给条目挂上标签；已存在时不重复插入
    ///
    /// # 参数
    /// - `item_id`: 条目主键
    /// - `tag_id`: 标签主键
    ///
    /// # 返回
    /// `Ok(true)` 表示新建关联，`Ok(false)` 表示关联已存在；条目/标签不存在或写库失败返回错误。
    fn add_item_tag(&self, item_id: i64, tag_id: i64) -> Result<bool, String>;

    /// 移除条目的某个标签
    ///
    /// # 参数
    /// - `item_id`: 条目主键
    /// - `tag_id`: 标签主键
    ///
    /// # 返回
    /// 移除成功返回 `Ok(())`；写库失败返回错误信息。
    fn remove_item_tag(&self, item_id: i64, tag_id: i64) -> Result<(), String>;

    /// 批量取多个条目的标签名，供列表水合避免逐条查询
    ///
    /// # 参数
    /// - `item_ids`: 条目主键列表
    ///
    /// # 返回
    /// 条目 id → 标签名列表（按名称升序）的映射；查询失败返回错误信息。
    fn tags_for_items(&self, item_ids: &[i64]) -> Result<HashMap<i64, Vec<String>>, String>;
}
