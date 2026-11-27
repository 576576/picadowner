use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::input::InputState;
use gpui_kit::{App, AppContext as _, Context, Entity, Image, Window};
use picadowner_core::config::{Config, ProxyMode, ThemePref};
use picadowner_core::context::AppContext;
use picadowner_core::download_manager::DownloadTaskState;
use picadowner_core::events::{CoreEvent, DownloadTaskEvent, LogEvent};
use picadowner_core::responses::UserProfileDetailRespData;
use picadowner_core::types::{
    Comic, DownloadFormat, GetFavoriteResult, GetRankResult, SearchResult,
};
use tokio::sync::mpsc::UnboundedReceiver;

/// 封面/头像缓存：图片由 core 的 HTTP 客户端下载后转成 GPUI Image。
#[derive(Default)]
pub struct ImageCache {
    images: HashMap<String, Arc<Image>>,
    pending: HashSet<String>,
}

impl ImageCache {
    pub fn get(&self, url: &str) -> Option<Arc<Image>> {
        self.images.get(url).cloned()
    }

    /// 返回 false 表示已经在加载或已缓存，不需要重复发起请求。
    pub fn begin_load(&mut self, url: String) -> bool {
        if self.images.contains_key(&url) || self.pending.contains(&url) {
            return false;
        }
        self.pending.insert(url);
        true
    }

    pub fn finish_load(&mut self, url: &str, image: Option<Arc<Image>>) {
        self.pending.remove(url);
        if let Some(image) = image {
            self.images.insert(url.to_string(), image);
        }
    }
}

/// 应用内弹出通知的类型，对应旧 Tauri 版 n-message 的 success/error。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
}

/// 待弹出的通知。set_status/set_error 只能拿到 Context<AppState>，
/// 而 push_notification 需要 Window，因此先入队，由 RootView::render 消费。
#[derive(Debug, Clone)]
pub struct PendingToast {
    pub kind: ToastKind,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ProgressItem {
    pub chapter_id: String,
    pub comic_title: String,
    pub chapter_title: String,
    pub state: DownloadTaskState,
    pub downloaded: u32,
    pub total: u32,
    pub sleeping_sec: u64,
}

/// 替代旧 Vue 项目里的 Pinia store：所有跨页面状态都在这里，core 事件只更新本实体。
pub struct AppState {
    pub core: AppContext,
    pub config: Config,
    pub theme_pref: ThemePref,
    pub profile: Option<UserProfileDetailRespData>,
    pub tab: usize,
    pub progress_tab: usize,
    pub search_sort: usize,
    pub search_page: i64,
    pub favorite_sort: usize,
    pub favorite_page: i64,
    pub downloaded_page: usize,
    pub rank_type: usize,
    pub search: Option<SearchResult>,
    pub favorite: Option<GetFavoriteResult>,
    pub rank: Option<GetRankResult>,
    pub downloaded: Vec<Comic>,
    pub picked: Option<Comic>,
    pub checked_chapters: Vec<String>,
    pub checked_downloaded: Vec<String>,
    pub progresses: Vec<ProgressItem>,
    pub logs: Vec<LogEvent>,
    pub speed: String,
    pub batch_status: String,
    pub pending_toasts: Vec<PendingToast>,
    pub images: Entity<ImageCache>,
    pub keyword: Entity<InputState>,
    pub comic_id_input: Entity<InputState>,
    pub token_input: Entity<InputState>,
    pub login_email: Entity<InputState>,
    pub login_password: Entity<InputState>,
    pub config_download_dir: Entity<InputState>,
    pub config_export_dir: Entity<InputState>,
    pub config_chapter_concurrency: Entity<InputState>,
    pub config_img_concurrency: Entity<InputState>,
    pub config_dir_fmt: Entity<InputState>,
    pub config_proxy_host: Entity<InputState>,
    pub config_proxy_port: Entity<InputState>,
    pub config_chapter_interval: Entity<InputState>,
    pub config_img_interval: Entity<InputState>,
    pub config_favorite_interval: Entity<InputState>,
    pub config_update_interval: Entity<InputState>,
    pub config_download_format: DownloadFormat,
    pub config_proxy_mode: ProxyMode,
    pub config_enable_file_logger: bool,
    pub config_should_download_cover: bool,
}

impl AppState {
    pub fn new(window: &mut Window, cx: &mut App) -> anyhow::Result<(Self, UnboundedReceiver<CoreEvent>)> {
        let (core, receiver) = AppContext::new()?;
        let config = core.config().get();
        let theme_pref = config.theme_mode;
        picadowner_core::logger::init(&core)?;

        let images = cx.new(|_| ImageCache::default());
        let keyword = cx.new(|cx| InputState::new(window, cx).placeholder("搜索漫画..."));
        let comic_id_input = cx.new(|cx| InputState::new(window, cx).placeholder("漫画ID"));
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("手动输入或点击右侧的按钮登录")
                .default_value(config.token.clone())
        });
        let login_email = cx.new(|cx| InputState::new(window, cx).placeholder("邮箱"));
        let login_password = cx
            .new(|cx| InputState::new(window, cx).placeholder("密码").masked(true));
        let config_download_dir = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("下载目录")
                .default_value(config.download_dir.display().to_string())
        });
        let config_export_dir = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("导出目录")
                .default_value(config.export_dir.display().to_string())
        });
        let config_chapter_concurrency = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("章节并发数")
                .default_value(config.chapter_concurrency.to_string())
        });
        let config_img_concurrency = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("图片并发数")
                .default_value(config.img_concurrency.to_string())
        });
        let config_dir_fmt = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("下载目录格式")
                .default_value(config.dir_fmt.clone())
        });
        let config_proxy_host = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("代理主机")
                .default_value(config.proxy_host.clone())
        });
        let config_proxy_port = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("代理端口")
                .default_value(config.proxy_port.to_string())
        });
        let config_chapter_interval = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("章节休息秒数")
                .default_value(config.chapter_download_interval_sec.to_string())
        });
        let config_img_interval = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("图片休息秒数")
                .default_value(config.img_download_interval_sec.to_string())
        });
        let config_favorite_interval = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("收藏夹休息秒数")
                .default_value(config.download_all_favorites_interval_sec.to_string())
        });
        let config_update_interval = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("更新库存休息秒数")
                .default_value(config.update_downloaded_comics_interval_sec.to_string())
        });

        Ok((
            Self {
                core,
                config: config.clone(),
                theme_pref,
                profile: None,
                tab: 0,
                progress_tab: 0,
                search_sort: 0,
                search_page: 1,
                favorite_sort: 0,
                favorite_page: 1,
                downloaded_page: 1,
                rank_type: 1,
                search: None,
                favorite: None,
                rank: None,
                downloaded: Vec::new(),
                picked: None,
                checked_chapters: Vec::new(),
                checked_downloaded: Vec::new(),
                progresses: Vec::new(),
                logs: Vec::new(),
                speed: "0.00MB/s".to_string(),
                batch_status: String::new(),
                pending_toasts: Vec::new(),
                images,
                keyword,
                comic_id_input,
                token_input,
                login_email,
                login_password,
                config_download_dir,
                config_export_dir,
                config_chapter_concurrency,
                config_img_concurrency,
                config_dir_fmt,
                config_proxy_host,
                config_proxy_port,
                config_chapter_interval,
                config_img_interval,
                config_favorite_interval,
                config_update_interval,
                config_download_format: config.download_format,
                config_proxy_mode: config.proxy_mode,
                config_enable_file_logger: config.enable_file_logger,
                config_should_download_cover: config.should_download_cover,
            },
            receiver,
        ))
    }

    pub fn core(&self) -> AppContext {
        self.core.clone()
    }

    /// 把配置对话框中各输入框/开关的当前值同步进 config 并立即落盘。
    /// 旧 Tauri 版通过 v-model 直接改 store.config 并 watch 保存，没有"保存"按钮；
    /// GPUI 版改为每次修改都调用本方法，实现同样的即时生效。
    pub fn persist_config(&mut self, cx: &mut Context<Self>) {
        let mut config = self.config.clone();
        config.download_dir = PathBuf::from(self.config_download_dir.read(cx).value().to_string());
        config.export_dir = PathBuf::from(self.config_export_dir.read(cx).value().to_string());
        config.dir_fmt = self.config_dir_fmt.read(cx).value().to_string();
        config.proxy_host = self.config_proxy_host.read(cx).value().to_string();
        if let Ok(v) = self.config_proxy_port.read(cx).value().parse::<u16>() {
            config.proxy_port = v;
        }
        if let Ok(v) = self.config_chapter_concurrency.read(cx).value().parse::<usize>() {
            config.chapter_concurrency = v.max(1);
        }
        if let Ok(v) = self.config_img_concurrency.read(cx).value().parse::<usize>() {
            config.img_concurrency = v.max(1);
        }
        if let Ok(v) = self.config_chapter_interval.read(cx).value().parse::<u64>() {
            config.chapter_download_interval_sec = v;
        }
        if let Ok(v) = self.config_img_interval.read(cx).value().parse::<u64>() {
            config.img_download_interval_sec = v;
        }
        if let Ok(v) = self.config_favorite_interval.read(cx).value().parse::<u64>() {
            config.download_all_favorites_interval_sec = v;
        }
        if let Ok(v) = self.config_update_interval.read(cx).value().parse::<u64>() {
            config.update_downloaded_comics_interval_sec = v;
        }
        config.download_format = self.config_download_format;
        config.proxy_mode = self.config_proxy_mode;
        config.enable_file_logger = self.config_enable_file_logger;
        config.should_download_cover = self.config_should_download_cover;
        config.theme_mode = self.theme_pref;

        let core = self.core.clone();
        let result = picadowner_core::service::save_config(core, config.clone());
        match result {
            Ok(()) => {
                self.config = config;
            }
            Err(err) => {
                self.pending_toasts.push(PendingToast {
                    kind: ToastKind::Error,
                    message: format!("保存配置失败: {}", err.err_message),
                });
            }
        }
        cx.notify();
    }

    /// 成功/提示类消息以应用内弹出通知呈现（替代旧版顶部状态栏）。
    pub fn set_status(&mut self, status: impl Into<String>, cx: &mut Context<Self>) {
        let message = status.into();
        self.pending_toasts.push(PendingToast {
            kind: ToastKind::Success,
            message,
        });
        cx.notify();
    }

    pub fn set_error(&mut self, title: &str, err: impl std::fmt::Display, cx: &mut Context<Self>) {
        self.pending_toasts.push(PendingToast {
            kind: ToastKind::Error,
            message: format!("{title}: {err}"),
        });
        cx.notify();
    }

    pub fn apply_event(&mut self, event: CoreEvent, cx: &mut Context<Self>) {
        match event {
            CoreEvent::DownloadSpeed(e) => self.speed = e.speed,
            CoreEvent::DownloadSleeping(e) => {
                if let Some(item) = self.progresses.iter_mut().find(|p| p.chapter_id == e.id) {
                    item.sleeping_sec = e.remaining_sec;
                }
            }
            CoreEvent::DownloadTask(DownloadTaskEvent::Create {
                state,
                comic,
                chapter_info,
                downloaded_img_count,
                total_img_count,
            }) => {
                self.progresses.retain(|p| p.chapter_id != chapter_info.chapter_id);
                self.progresses.push(ProgressItem {
                    chapter_id: chapter_info.chapter_id.clone(),
                    comic_title: comic.title.clone(),
                    chapter_title: chapter_info.chapter_title.clone(),
                    state,
                    downloaded: downloaded_img_count,
                    total: total_img_count,
                    sleeping_sec: 0,
                });
            }
            CoreEvent::DownloadTask(DownloadTaskEvent::Update {
                chapter_id,
                state,
                downloaded_img_count,
                total_img_count,
            }) => {
                if let Some(item) = self.progresses.iter_mut().find(|p| p.chapter_id == chapter_id) {
                    item.state = state;
                    item.downloaded = downloaded_img_count;
                    item.total = total_img_count;
                    if state == DownloadTaskState::Completed {
                        item.sleeping_sec = 0;
                    }
                }
            }
            CoreEvent::Log(log) => {
                self.logs.push(log);
                if self.logs.len() > 1000 {
                    self.logs.remove(0);
                }
            }
            CoreEvent::ExportCbz(e) => {
                self.batch_status = format!("CBZ 导出事件: {e:?}");
            }
            CoreEvent::ExportPdf(e) => {
                self.batch_status = format!("PDF 导出事件: {e:?}");
            }
            CoreEvent::DownloadAllFavorites(e) => {
                self.batch_status = format!("下载收藏夹: {e:?}");
            }
            CoreEvent::UpdateDownloadedComics(e) => {
                self.batch_status = format!("更新库存: {e:?}");
            }
        }
        cx.notify();
    }
}
