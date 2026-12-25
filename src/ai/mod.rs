//! 离线发现模型。目录查询不读取密钥、不发起网络请求。
mod catalog;

pub use catalog::{Capabilities, Catalog, CatalogError, Model, ModelId, Protocol};
