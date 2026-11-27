use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use keyring::v1::Entry;
use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use serde::{Deserialize, Serialize};

use crate::context::AppPaths;
use crate::types::DownloadFormat;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// 运行时始终保存已解析的 token；落盘时若密钥链可用则清空此字段。
    pub token: String,
    pub download_dir: PathBuf,
    pub export_dir: PathBuf,
    pub enable_file_logger: bool,
    pub download_format: DownloadFormat,
    pub dir_fmt: String,
    pub proxy_mode: ProxyMode,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub chapter_concurrency: usize,
    pub chapter_download_interval_sec: u64,
    pub img_concurrency: usize,
    pub img_download_interval_sec: u64,
    pub download_all_favorites_interval_sec: u64,
    pub update_downloaded_comics_interval_sec: u64,
    pub should_download_cover: bool,
    /// 新增：浅色 / 深色 / 跟随系统，默认 System。
    pub theme_mode: ThemePref,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemePref {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ProxyMode {
    #[default]
    System,
    NoProxy,
    Custom,
}

impl Config {
    fn default(app_data_dir: &Path) -> Config {
        Config {
            token: String::new(),
            download_dir: app_data_dir.join("漫画下载"),
            export_dir: app_data_dir.join("漫画导出"),
            enable_file_logger: true,
            download_format: DownloadFormat::default(),
            dir_fmt: "{comic_title}/{order} {chapter_title}".to_string(),
            proxy_mode: ProxyMode::System,
            proxy_host: "127.0.0.1".to_string(),
            proxy_port: 7890,
            chapter_concurrency: 3,
            chapter_download_interval_sec: 0,
            img_concurrency: 20,
            img_download_interval_sec: 0,
            download_all_favorites_interval_sec: 0,
            update_downloaded_comics_interval_sec: 0,
            should_download_cover: true,
            theme_mode: ThemePref::System,
        }
    }

    /// 旧版本升级时补齐新增字段，避免配置被整体重置。
    fn merge_config(config_string: &str, app_data_dir: &Path) -> Config {
        let Ok(mut json_value) = serde_json::from_str::<serde_json::Value>(config_string) else {
            return Config::default(app_data_dir);
        };
        let serde_json::Value::Object(ref mut map) = json_value else {
            return Config::default(app_data_dir);
        };
        let Ok(default_config_value) = serde_json::to_value(Config::default(app_data_dir)) else {
            return Config::default(app_data_dir);
        };
        let serde_json::Value::Object(default_map) = default_config_value else {
            return Config::default(app_data_dir);
        };
        for (key, value) in default_map {
            map.entry(key).or_insert(value);
        }
        let Ok(config) = serde_json::from_value(json_value) else {
            return Config::default(app_data_dir);
        };
        config
    }

    fn from_file(path: &Path, app_data_dir: &Path) -> anyhow::Result<Config> {
        if !path.exists() {
            return Ok(Config::default(app_data_dir));
        }
        let config_string = std::fs::read_to_string(path)
            .with_context(|| format!("读取配置文件`{}`失败", path.display()))?;
        match serde_json::from_str::<Config>(&config_string) {
            Ok(config) => Ok(config),
            Err(_) => Ok(Config::merge_config(&config_string, app_data_dir)),
        }
    }
}

/// token 的跨平台安全存储：优先系统密钥链，失败时回退旧明文配置。
#[derive(Clone)]
struct TokenStore {
    service: String,
    account: String,
}

impl TokenStore {
    fn new() -> Self {
        Self {
            service: "com.lanyeeee.picacomic-downloader".to_string(),
            account: "authorization_token".to_string(),
        }
    }

    fn entry(&self) -> keyring::v1::Result<Entry> {
        Entry::new(&self.service, &self.account)
    }

    /// 启动时解析 token：密钥链优先，读不到则沿用旧 config.json 的明文。
    fn load(&self, legacy_token: &str) -> String {
        match self.entry().and_then(|entry| entry.get_password()) {
            Ok(token) if !token.is_empty() => token,
            _ => legacy_token.to_string(),
        }
    }

    /// 写入密钥链；成功返回 true，调用方即可把明文从磁盘移除。
    fn persist(&self, token: &str) -> bool {
        if token.is_empty() {
            return false;
        }
        match self.entry().and_then(|entry| entry.set_password(token)) {
            Ok(()) => true,
            Err(err) => {
                tracing::warn!(%err, "写入系统密钥链失败，token 暂存于 config.json");
                false
            }
        }
    }
}

/// 配置的进程内持有者；保留 `read()` 以便沿用旧代码的读取方式。
#[derive(Clone)]
pub struct ConfigStore {
    inner: Arc<RwLock<Config>>,
    path: PathBuf,
    token_store: TokenStore,
}

impl ConfigStore {
    pub fn load(paths: &AppPaths) -> anyhow::Result<Self> {
        let path = paths.config_path();
        let mut config = Config::from_file(&path, &paths.data_dir)?;
        let resolved = TokenStore::new().load(&config.token);
        config.token = resolved;
        let store = Self {
            inner: Arc::new(RwLock::new(config)),
            path,
            token_store: TokenStore::new(),
        };
        store.save()?;
        Ok(store)
    }

    pub fn read(&self) -> RwLockReadGuard<'_, Config> {
        self.inner.read()
    }

    /// 兼容旧代码中的 `.get_config().inner().read()` 写法。
    pub fn inner(&self) -> &RwLock<Config> {
        &self.inner
    }

    pub fn get(&self) -> Config {
        self.inner.read().clone()
    }

    pub fn write(&self) -> RwLockWriteGuard<'_, Config> {
        self.inner.write()
    }

    pub fn replace(&self, config: Config) {
        *self.inner.write() = config;
    }

    pub fn token(&self) -> String {
        self.inner.read().token.clone()
    }

    /// 落盘：token 优先进密钥链；只有密钥链不可用时才写回明文。
    pub fn save(&self) -> anyhow::Result<()> {
        let mut to_save = self.inner.read().clone();
        if self.token_store.persist(&to_save.token) {
            to_save.token.clear();
        }
        let config_string = serde_json::to_string_pretty(&to_save)
            .context("序列化配置失败")?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("创建配置目录`{}`失败", parent.display()))?;
        }
        std::fs::write(&self.path, config_string)
            .with_context(|| format!("写入配置`{}`失败", self.path.display()))?;
        Ok(())
    }
}
