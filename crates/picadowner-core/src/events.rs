use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    download_manager::DownloadTaskState,
    types::{ChapterInfo, Comic, LogLevel},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSpeedEvent {
    pub speed: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSleepingEvent {
    pub id: String,
    pub remaining_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum DownloadTaskEvent {
    #[serde(rename_all = "camelCase")]
    Create {
        state: DownloadTaskState,
        comic: Box<Comic>,
        chapter_info: Box<ChapterInfo>,
        downloaded_img_count: u32,
        total_img_count: u32,
    },

    #[serde(rename_all = "camelCase")]
    Update {
        chapter_id: String,
        state: DownloadTaskState,
        downloaded_img_count: u32,
        total_img_count: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum ExportCbzEvent {
    #[serde(rename_all = "camelCase")]
    Start {
        uuid: String,
        comic_title: String,
        total: u32,
    },
    #[serde(rename_all = "camelCase")]
    Progress { uuid: String, current: u32 },
    #[serde(rename_all = "camelCase")]
    Error { uuid: String },
    #[serde(rename_all = "camelCase")]
    End {
        uuid: String,
        chapter_export_dir: PathBuf,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum ExportPdfEvent {
    #[serde(rename_all = "camelCase")]
    CreateStart {
        uuid: String,
        comic_title: String,
        total: u32,
    },
    #[serde(rename_all = "camelCase")]
    CreateProgress { uuid: String, current: u32 },
    #[serde(rename_all = "camelCase")]
    CreateError { uuid: String },
    #[serde(rename_all = "camelCase")]
    CreateEnd {
        uuid: String,
        chapter_export_dir: PathBuf,
    },

    #[serde(rename_all = "camelCase")]
    MergeStart { uuid: String, comic_title: String },
    #[serde(rename_all = "camelCase")]
    MergeError { uuid: String },
    #[serde(rename_all = "camelCase")]
    MergeEnd {
        uuid: String,
        chapter_export_dir: PathBuf,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEvent {
    pub timestamp: String,
    pub level: LogLevel,
    pub fields: HashMap<String, serde_json::Value>,
    pub target: String,
    pub filename: String,
    #[serde(rename = "line_number")]
    pub line_number: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum DownloadAllFavoritesEvent {
    #[serde(rename_all = "camelCase")]
    GettingFavorites,

    #[serde(rename_all = "camelCase")]
    GettingComics { current: i64, total: i64 },

    #[serde(rename_all = "camelCase")]
    EndGetComics,

    #[serde(rename_all = "camelCase")]
    StartCreateDownloadTasks {
        comic_id: String,
        comic_title: String,
        current: i64,
        total: i64,
    },

    #[serde(rename_all = "camelCase")]
    CreatingDownloadTask { comic_id: String, current: i64 },

    #[serde(rename_all = "camelCase")]
    EndCreateDownloadTasks { comic_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum UpdateDownloadedComicsEvent {
    #[serde(rename_all = "camelCase")]
    GetComicStart { total: i64 },

    #[serde(rename_all = "camelCase")]
    GetComicProgress { current: i64, total: i64 },

    #[serde(rename_all = "camelCase")]
    CreateDownloadTasksStart {
        comic_id: String,
        comic_title: String,
        current: i64,
        total: i64,
    },

    #[serde(rename_all = "camelCase")]
    CreateDownloadTaskProgress { comic_id: String, current: i64 },

    #[serde(rename_all = "camelCase")]
    CreateDownloadTasksEnd { comic_id: String },

    #[serde(rename_all = "camelCase")]
    GetComicEnd,
}

/// core 向 UI 发送的所有事件；UI 侧的 bridge 负责把事件投递到 GPUI 前台实体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CoreEvent {
    DownloadSpeed(DownloadSpeedEvent),
    DownloadSleeping(DownloadSleepingEvent),
    DownloadTask(DownloadTaskEvent),
    DownloadAllFavorites(DownloadAllFavoritesEvent),
    UpdateDownloadedComics(UpdateDownloadedComicsEvent),
    ExportCbz(ExportCbzEvent),
    ExportPdf(ExportPdfEvent),
    Log(LogEvent),
}

/// 让旧代码里形如 `Event::X { .. }.emit(app)` 的调用继续工作，
/// 只是发送目标从 Tauri 事件系统换成 core 的 mpsc 通道。
pub trait Emit {
    fn emit(self, app: &crate::context::AppContext);
}

macro_rules! impl_emit {
    ($($event:ty => $variant:ident),+ $(,)?) => {
        $(
            impl Emit for $event {
                fn emit(self, app: &crate::context::AppContext) {
                    app.events().emit(CoreEvent::$variant(self));
                }
            }
        )+
    };
}

impl_emit! {
    DownloadSpeedEvent => DownloadSpeed,
    DownloadSleepingEvent => DownloadSleeping,
    DownloadTaskEvent => DownloadTask,
    DownloadAllFavoritesEvent => DownloadAllFavorites,
    UpdateDownloadedComicsEvent => UpdateDownloadedComics,
    ExportCbzEvent => ExportCbz,
    ExportPdfEvent => ExportPdf,
    LogEvent => Log,
}
