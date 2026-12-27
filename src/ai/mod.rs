//! 模型发现与调用。目录查询不读取密钥、不发起网络请求。
mod catalog;

pub use catalog::{
    Authentication, Capabilities, Catalog, CatalogError, CatalogLayers, Declaration, Defaults,
    LayerError, LayeredCatalog, Modality, Model, ModelId, ModelSource, Pricing, Protocol,
};

mod invoke;
pub use invoke::*;

mod http;
mod response_json;
pub use http::HttpAdapter;
