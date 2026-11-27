use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use anyhow::Context;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::config::ConfigStore;
use crate::download_manager::DownloadManager;
use crate::events::CoreEvent;
use crate::pica_client::PicaClient;

/// 与 Tauri 2 相同的 app_data_dir 标识，确保旧用户配置路径不变化。
pub const APP_IDENTIFIER: &str = "com.lanyeeee.picacomic-downloader";

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub data_dir: PathBuf,
}

impl AppPaths {
    pub fn discover() -> anyhow::Result<Self> {
        let base = dirs::data_dir().context("无法定位系统数据目录")?;
        let data_dir = base.join(APP_IDENTIFIER);
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("创建数据目录`{}`失败", data_dir.display()))?;
        Ok(Self { data_dir })
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("日志")
    }
}

#[derive(Clone)]
pub struct EventBus {
    tx: UnboundedSender<CoreEvent>,
}

impl EventBus {
    fn new() -> (Self, UnboundedReceiver<CoreEvent>) {
        let (tx, rx) = unbounded_channel();
        (Self { tx }, rx)
    }

    pub fn emit(&self, event: CoreEvent) {
        let _ = self.tx.send(event);
    }
}

/// core 的全局句柄。UI 只通过它调用业务能力，不接触任何 WebView / Tauri 类型。
#[derive(Clone)]
pub struct AppContext {
    paths: Arc<AppPaths>,
    config: Arc<ConfigStore>,
    events: EventBus,
    pica_client: Arc<OnceLock<Arc<PicaClient>>>,
    download_manager: Arc<OnceLock<Arc<DownloadManager>>>,
}

impl AppContext {
    /// 返回的 receiver 由 UI 的 bridge 消费；core 侧只持有 sender。
    pub fn new() -> anyhow::Result<(Self, UnboundedReceiver<CoreEvent>)> {
        let paths = Arc::new(AppPaths::discover()?);
        let (events, receiver) = EventBus::new();
        let config = Arc::new(ConfigStore::load(&paths)?);

        let ctx = Self {
            paths,
            config,
            events,
            pica_client: Arc::new(OnceLock::new()),
            download_manager: Arc::new(OnceLock::new()),
        };
        let pica_client = Arc::new(PicaClient::new(ctx.clone()));
        ctx.pica_client
            .set(pica_client)
            .map_err(|_| anyhow::anyhow!("PicaClient 重复初始化"))?;
        let manager = Arc::new(DownloadManager::new(ctx.clone()));
        ctx.download_manager
            .set(manager)
            .map_err(|_| anyhow::anyhow!("DownloadManager 重复初始化"))?;
        Ok((ctx, receiver))
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn config(&self) -> &ConfigStore {
        &self.config
    }

    pub fn pica_client(&self) -> &PicaClient {
        self.pica_client
            .get()
            .expect("PicaClient 尚未初始化")
            .as_ref()
    }

    pub fn events(&self) -> &EventBus {
        &self.events
    }

    pub fn download_manager(&self) -> &DownloadManager {
        self.download_manager
            .get()
            .expect("DownloadManager 尚未初始化")
            .as_ref()
    }
}
