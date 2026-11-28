//! 领域层（Domain）
//!
//! DDD 核心：实体、值对象、仓储 trait、领域服务。
//! 只依赖标准库、serde 与纯正则工具，不依赖 tauri / 任何 IO 实现。

pub mod entity;
pub mod metrics;
pub mod repository;
pub mod service;
pub mod sync;
pub mod value_object;
