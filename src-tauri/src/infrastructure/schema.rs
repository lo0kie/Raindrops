//! Diesel schema：表的类型化声明，替代手写 CREATE TABLE / SELECT 字符串。
//! 字段类型与 domain 实体一一对应。

diesel::table! {
    clipboard_items (id) {
        id -> Integer,
        content -> Text,
        kind -> Text,
        is_url -> Bool,
        fingerprint -> Text,
        pinned -> Bool,
        created_at -> BigInt,
        sort_order -> BigInt,
        source_app -> Nullable<Text>,
        source_title -> Nullable<Text>,
        html -> Nullable<Text>,
    }
}

diesel::table! {
    app_settings (key) {
        key -> Text,
        value -> Text,
    }
}

diesel::table! {
    clipboard_images (item_id) {
        item_id -> Integer,
        png -> Binary,
        thumb_png -> Binary,
        width -> Integer,
        height -> Integer,
    }
}

diesel::table! {
    tags (id) {
        id -> Integer,
        name -> Text,
        color -> Nullable<Text>,
        created_at -> BigInt,
    }
}

diesel::table! {
    item_tags (item_id, tag_id) {
        item_id -> Integer,
        tag_id -> Integer,
    }
}

diesel::joinable!(item_tags -> clipboard_items (item_id));
diesel::joinable!(item_tags -> tags (tag_id));

diesel::allow_tables_to_appear_in_same_query!(clipboard_items, app_settings, clipboard_images, tags, item_tags,);
