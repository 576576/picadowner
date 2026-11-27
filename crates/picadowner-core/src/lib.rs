//! Picadowner 的业务核心：网络、下载、配置、导出与日志。
//! 不依赖 Tauri / GPUI，可在无窗口环境下测试。

pub mod config;
pub mod context;
pub mod download_manager;
pub mod errors;
pub mod events;
pub mod export;
pub mod extensions;
pub mod logger;
pub mod pica_client;
pub mod responses;
pub mod service;
pub mod types;
pub mod utils;

pub use config::ThemePref;
pub use context::{AppContext, AppPaths, EventBus};
