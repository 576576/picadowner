use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::base::{Selectable, StyledExt as _};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    input::{Input, InputState},
    label::Label,
    pagination::Pagination,
    tab::{Tab, TabBar, TabVariant},
    scroll::ScrollableElement,
    switch::Switch,
    ActiveTheme as _, Disableable, Icon, Sizable, ThemeStyled, WindowExt,
};
use gpui_kit::component::notification::Notification;
use gpui_kit::assets::IconName;
use gpui_kit::Anchor;
use gpui_kit::*;
use gpui_kit::{Image, ImageFormat};
use picadowner_core::config::{ProxyMode, ThemePref};
use picadowner_core::download_manager::DownloadTaskState;
use picadowner_core::errors::CommandResult;
use picadowner_core::responses::{ImageRespData, UserProfileDetailRespData};
use picadowner_core::types::{DownloadFormat, GetFavoriteSort, RankType, SearchSort};

use crate::state::{AppState, ProgressItem, ToastKind};

// 与旧 Tauri 版保持一致的页签顺序：本地库存排在章节详情之前。
const TABS: [&str; 5] = ["搜索", "收藏夹", "排行榜", "本地库存", "章节详情"];
const PROGRESS_TABS: [&str; 3] = ["未完成", "已完成", "导出进度"];
const FALLBACK_AVATAR: &str =
    "https://storage-b.picacomic.com/static/b3411e38-32f2-4ec4-a46c-2edee925dbbd.jpg";

fn image_url(file_server: &str, path: &str) -> String {
    if file_server.is_empty() || path.is_empty() {
        return FALLBACK_AVATAR.to_string();
    }
    format!(
        "{}/static/{}",
        file_server.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn gpu_image_format(name: &str) -> Option<ImageFormat> {
    match name {
        "Png" => Some(ImageFormat::Png),
        "Jpeg" | "Jpg" => Some(ImageFormat::Jpeg),
        "Webp" => Some(ImageFormat::Webp),
        "Gif" => Some(ImageFormat::Gif),
        "Svg" => Some(ImageFormat::Svg),
        "Bmp" => Some(ImageFormat::Bmp),
        "Tiff" => Some(ImageFormat::Tiff),
        "Ico" => Some(ImageFormat::Ico),
        "Pnm" => Some(ImageFormat::Pnm),
        _ => None,
    }
}

fn thumb_url(thumb: &ImageRespData) -> String {
    image_url(&thumb.file_server, &thumb.path)
}

/// 本地封面扩展名 -> GPUI 图片格式。
fn local_image_format(path: &std::path::Path) -> Option<ImageFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "webp" => Some(ImageFormat::Webp),
        "gif" => Some(ImageFormat::Gif),
        "bmp" => Some(ImageFormat::Bmp),
        "ico" => Some(ImageFormat::Ico),
        "tif" | "tiff" => Some(ImageFormat::Tiff),
        _ => None,
    }
}

/// 封面加载中/加载失败占位：图标在给定区域内上下左右居中。
fn cover_placeholder(width: f32, height: f32, bg: Hsla, loading: bool) -> AnyElement {
    let icon = if loading {
        IconName::LoaderCircle
    } else {
        IconName::ImageOff
    };
    div()
        .w(px(width))
        .h(px(height))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).with_size(px(28.)))
        .into_any_element()
}

fn avatar_url(profile: &UserProfileDetailRespData) -> String {
    image_url(&profile.avatar.file_server, &profile.avatar.path)
}

fn set_input_value(input: &Entity<InputState>, value: String, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.set_value(value, window, cx));
}

fn settings_input_row2(
    label1: &'static str,
    input1: &Entity<InputState>,
    label2: &'static str,
    input2: &Entity<InputState>,
) -> AnyElement {
    div()
        .h_flex()
        .gap_1()
        .child(Label::new(label1).id(format!("settings-label-{label1}")).w(px(120.)))
        .child(Input::new(input1).flex_1())
        .child(Label::new(label2).id(format!("settings-label-{label2}")).w(px(120.)))
        .child(Input::new(input2).flex_1())
        .into_any_element()
}

/// 单行：标签 + 输入框 + 单位（单位紧跟输入框，如旧版 n-input-group-label）。
fn settings_input_row_unit(
    label: &'static str,
    input: &Entity<InputState>,
    unit: &'static str,
) -> AnyElement {
    div()
        .h_flex()
        .gap_1()
        .items_center()
        .child(Label::new(label).id(format!("settings-label-{label}")).w(px(300.)))
        .child(Input::new(input).w(px(90.)))
        .child(Label::new(unit).id(format!("settings-unit-{label}")))
        .into_any_element()
}

/// 双行：标签1 + 输入框1 + 标签2 + 输入框2 + 单位。
fn settings_input_row2_unit(
    label1: &'static str,
    input1: &Entity<InputState>,
    label2: &'static str,
    input2: &Entity<InputState>,
    unit: &'static str,
) -> AnyElement {
    div()
        .h_flex()
        .gap_1()
        .items_center()
        .child(Label::new(label1).id(format!("settings-label-{label1}")).w(px(100.)))
        .child(Input::new(input1).w(px(60.)))
        .child(Label::new(label2).id(format!("settings-label-{label2}")).w(px(190.)))
        .child(Input::new(input2).w(px(60.)))
        .child(Label::new(unit).id(format!("settings-unit-{label2}")))
        .into_any_element()
}

fn state_label(state: DownloadTaskState) -> &'static str {
    match state {
        DownloadTaskState::Pending => "排队中",
        DownloadTaskState::Downloading => "下载中",
        DownloadTaskState::Paused => "已暂停",
        DownloadTaskState::Cancelled => "已取消",
        DownloadTaskState::Completed => "已完成",
        DownloadTaskState::Failed => "失败",
    }
}

fn search_sort(index: usize) -> SearchSort {
    match index {
        1 => SearchSort::TimeOldest,
        2 => SearchSort::LikeMost,
        3 => SearchSort::ViewMost,
        _ => SearchSort::TimeNewest,
    }
}

fn favorite_sort(index: usize) -> GetFavoriteSort {
    if index == 1 {
        GetFavoriteSort::TimeOldest
    } else {
        GetFavoriteSort::TimeNewest
    }
}

fn rank_type(index: usize) -> RankType {
    match index {
        0 => RankType::Day,
        2 => RankType::Month,
        _ => RankType::Week,
    }
}

fn is_busy(state: DownloadTaskState) -> bool {
    matches!(
        state,
        DownloadTaskState::Pending | DownloadTaskState::Downloading | DownloadTaskState::Paused
    )
}

pub struct RootView {
    state: Entity<AppState>,
}

impl RootView {
    pub fn new(state: Entity<AppState>) -> Self {
        Self { state }
    }

    fn set_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.tab = index;
            cx.notify();
        });
        if index == 3 {
            self.load_downloaded(cx);
        }
    }

    fn set_progress_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.progress_tab = index;
            cx.notify();
        });
    }

    fn set_search_sort(&mut self, index: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.search_sort = index;
            s.search_page = 1;
            cx.notify();
        });
        self.search(cx);
    }

    /// 搜索翻页：更新页码后重新请求。
    fn set_search_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.search_page = page as i64;
            cx.notify();
        });
        self.search(cx);
    }

    fn set_favorite_sort(&mut self, index: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.favorite_sort = index;
            s.favorite_page = 1;
            cx.notify();
        });
        self.load_favorite(cx);
    }

    /// 收藏夹翻页：更新页码后重新请求。
    fn set_favorite_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.favorite_page = page as i64;
            cx.notify();
        });
        self.load_favorite(cx);
    }

    /// 本地库存翻页（Tauri 版在前端按 20 条分页）。
    fn set_downloaded_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.downloaded_page = page;
            cx.notify();
        });
    }

    fn set_rank_type(&mut self, index: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.rank_type = index;
            cx.notify();
        });
        self.load_rank(cx);
    }

    fn pick_comic_from_input(&self, cx: &mut Context<Self>) {
        let id = self.state.read(cx).comic_id_input.read(cx).value().trim().to_string();
        if id.is_empty() {
            self.state.update(cx, |s, cx| s.set_error("打开漫画失败", "请输入漫画ID", cx));
            return;
        }
        self.pick_comic(id, cx);
    }

    fn search(&self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let core = state.read(cx).core();
        let keyword = state.read(cx).keyword.read(cx).value().to_string();
        let sort = search_sort(state.read(cx).search_sort);
        let page = state.read(cx).search_page;
        cx.spawn(async move |_, cx| {
            let result = picadowner_core::service::search_comic(core, keyword, sort, page as i32, Vec::new())
            .await;
            let _ = state.update(cx, |s, cx| match result {
                Ok(v) => {
                    s.search = Some(v);
                    s.set_status("搜索完成", cx);
                }
                Err(err) => s.set_error("搜索失败", err.err_message, cx),
            });
        })
        .detach();
    }

    fn load_favorite(&self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let core = state.read(cx).core();
        let sort = favorite_sort(state.read(cx).favorite_sort);
        let page = state.read(cx).favorite_page;
        cx.spawn(async move |_, cx| {
            let result = picadowner_core::service::get_favorite(core, sort, page).await;
            let _ = state.update(cx, |s, cx| match result {
                Ok(v) => {
                    s.favorite = Some(v);
                    s.set_status("收藏夹加载完成", cx);
                }
                Err(err) => s.set_error("加载收藏夹失败", err.err_message, cx),
            });
        })
        .detach();
    }

    fn load_rank(&self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let core = state.read(cx).core();
        let kind = rank_type(state.read(cx).rank_type);
        cx.spawn(async move |_, cx| {
            let result = picadowner_core::service::get_rank(core, kind).await;
            let _ = state.update(cx, |s, cx| match result {
                Ok(v) => {
                    s.rank = Some(v);
                    s.set_status("排行榜加载完成", cx);
                }
                Err(err) => s.set_error("加载排行榜失败", err.err_message, cx),
            });
        })
        .detach();
    }

    fn load_downloaded(&self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let core = state.read(cx).core();
        cx.spawn(async move |_, cx| {
            let comics = picadowner_core::service::get_downloaded_comics(core);
            let _ = state.update(cx, |s, cx| {
                s.downloaded = comics;
                s.downloaded_page = 1;
                s.set_status("本地库存已刷新", cx);
            });
        })
        .detach();
    }

    fn pick_comic(&self, id: String, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let core = state.read(cx).core();
        cx.spawn(async move |_, cx| {
            let result = picadowner_core::service::get_comic(core, id).await;
            let _ = state.update(cx, |s, cx| match result {
                Ok(comic) => {
                    s.picked = Some(comic);
                    s.checked_chapters.clear();
                    s.tab = 4;
                    s.set_status("已选择漫画", cx);
                }
                Err(err) => s.set_error("获取漫画详情失败", err.err_message, cx),
            });
        })
        .detach();
    }

    fn run_core_async<F, Fut>(&self, cx: &mut Context<Self>, task: F, success: &'static str)
    where
        F: FnOnce(picadowner_core::context::AppContext) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = CommandResult<()>> + Send + 'static,
    {
        let state = self.state.clone();
        let core = state.read(cx).core();
        cx.spawn(async move |_, cx| {
            let result = task(core).await;
            let _ = state.update(cx, |s, cx| match result {
                Ok(()) => s.set_status(success, cx),
                Err(err) => s.set_error("操作失败", err.err_message, cx),
            });
        })
        .detach();
    }

    fn run_core_sync<F>(&self, cx: &mut Context<Self>, task: F, success: &'static str)
    where
        F: FnOnce(picadowner_core::context::AppContext) -> CommandResult<()> + Send + 'static,
    {
        let state = self.state.clone();
        let core = state.read(cx).core();
        let result = task(core);
        let _ = state.update(cx, |s, cx| match result {
            Ok(()) => s.set_status(success, cx),
            Err(err) => s.set_error("操作失败", err.err_message, cx),
        });
    }

    fn apply_token(&self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let token = state.read(cx).token_input.read(cx).value().trim().to_string();
        if token.is_empty() {
            state.update(cx, |s, cx| s.set_error("保存 token 失败", "请输入 token", cx));
            return;
        }
        let core = state.read(cx).core();
        let saved_token = token.clone();
        let result = picadowner_core::service::set_token(core.clone(), token);
        if let Err(err) = result {
            state.update(cx, |s, cx| s.set_error("保存 token 失败", err.err_message, cx));
            return;
        }
        state.update(cx, |s, cx| {
            s.config.token = saved_token;
            cx.notify();
        });
        cx.spawn(async move |_, cx| {
            let result = picadowner_core::service::get_user_profile(core).await;
            let _ = state.update(cx, |s, cx| match result {
                Ok(profile) => {
                    s.profile = Some(profile);
                    s.set_status("token 已保存到系统密钥链", cx);
                }
                Err(err) => s.set_error("获取用户信息失败", err.err_message, cx),
            });
        })
        .detach();
    }

    fn open_login(&self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.clone();

        window.open_dialog(cx, move |dialog, _window, cx| {
            let state = state.clone();
            let email = state.read(cx).login_email.clone();
            let password = state.read(cx).login_password.clone();
            dialog.title("账号登录").child(
                div().v_flex().gap_3()
                    .child(Input::new(&email))
                    .child(Input::new(&password))
                    .child(
                        div().h_flex().gap_2()
                            .child(
                                Button::new("login-submit").primary().icon(IconName::LogIn).label("登录").on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let state = state.clone();
                                    let core = state.read(cx).core();
                                    let email_value = email.read(cx).value().to_string();
                                    let password_value = password.read(cx).value().to_string();
                                    cx.spawn(async move |cx| {
                                        let result = picadowner_core::service::login(core.clone(), email_value, password_value).await;
                                        let _ = state.update(cx, |s, cx| match result {
                                            Ok(token) => {
                                                s.config.token = token.clone();
                                                let _ = picadowner_core::service::set_token(core.clone(), token);
                                                s.set_status("登录成功，token 已存入系统密钥链", cx);
                                            }
                                            Err(err) => s.set_error("登录失败", err.err_message, cx),
                                        });
                                    }).detach();
                                }),
                            )
                            .child(Button::new("login-cancel").label("取消").on_click(|_, window, cx| window.close_dialog(cx))),
                    ),
            )
        });
    }

    fn open_settings(&self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.clone();

        window.open_dialog(cx, move |dialog, _window, cx| {
            let state = state.clone();
            // 与旧 Tauri 版一致：没有保存/取消按钮，任何修改都立即落盘。
            // 监听所有配置输入框，触发 persist_config。
            let persist_inputs = [
                state.read(cx).config_download_dir.clone(),
                state.read(cx).config_export_dir.clone(),
                state.read(cx).config_chapter_concurrency.clone(),
                state.read(cx).config_img_concurrency.clone(),
                state.read(cx).config_dir_fmt.clone(),
                state.read(cx).config_proxy_host.clone(),
                state.read(cx).config_proxy_port.clone(),
                state.read(cx).config_chapter_interval.clone(),
                state.read(cx).config_img_interval.clone(),
                state.read(cx).config_favorite_interval.clone(),
                state.read(cx).config_update_interval.clone(),
            ];
            for input in &persist_inputs {
                let s = state.clone();
                let input = input.clone();
                cx.observe(&input, move |_, cx| {
                    s.update(cx, |st, cx| st.persist_config(cx));
                })
                .detach();
            }

            let download_input = state.read(cx).config_download_dir.clone();
            let export_input = state.read(cx).config_export_dir.clone();
            let chapter_input = state.read(cx).config_chapter_concurrency.clone();
            let img_input = state.read(cx).config_img_concurrency.clone();
            let dir_fmt_input = state.read(cx).config_dir_fmt.clone();
            let proxy_host_input = state.read(cx).config_proxy_host.clone();
            let proxy_port_input = state.read(cx).config_proxy_port.clone();
            let chapter_interval_input = state.read(cx).config_chapter_interval.clone();
            let img_interval_input = state.read(cx).config_img_interval.clone();
            let favorite_interval_input = state.read(cx).config_favorite_interval.clone();
            let update_interval_input = state.read(cx).config_update_interval.clone();
            let pref = state.read(cx).theme_pref;
            let download_format = state.read(cx).config_download_format;
            let proxy_mode = state.read(cx).config_proxy_mode;
            let download_cover = state.read(cx).config_should_download_cover;

            let mut format_buttons = Vec::new();
            for (index, (label, value, tip)) in [
                ("jpg", DownloadFormat::Jpeg, "原图不为 jpg 时，会自动转换为 jpg"),
                ("png", DownloadFormat::Png, "原图不为 png 时，会自动转换为 png"),
                ("webp", DownloadFormat::Webp, "原图不为 webp 时，会自动转换为 webp"),
                ("原始格式", DownloadFormat::Original, "保持原图格式，不做任何转换；不支持断点续传"),
            ]
            .into_iter()
            .enumerate()
            {
                let state = state.clone();
                format_buttons.push(
                    Button::new(format!("download-format-{index}"))
                        .label(label)
                        .tooltip(tip)
                        .selected(download_format == value)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| {
                                s.config_download_format = value;
                                s.persist_config(cx);
                            });
                        }),
                );
            }

            let mut proxy_buttons = Vec::new();
            for (index, (label, value)) in [
                ("系统代理", ProxyMode::System),
                ("直连", ProxyMode::NoProxy),
                ("自定义", ProxyMode::Custom),
            ]
            .into_iter()
            .enumerate()
            {
                let state = state.clone();
                proxy_buttons.push(
                    Button::new(format!("proxy-mode-{index}"))
                        .label(label)
                        .selected(proxy_mode == value)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| {
                                s.config_proxy_mode = value;
                                s.persist_config(cx);
                            });
                        }),
                );
            }

            // 目录格式的悬停说明，对齐旧版 SettingsDialog.vue 的 n-tooltip。
            let dir_fmt_tip = "用 / 分隔目录层级；至少两层（倒数第二层存漫画元数据，最后一层存章节元数据）。\n可用字段：comic_id 漫画ID、chapter_id 章节ID、comic_title 漫画标题、chapter_title 章节标题、author 作者、order 章节序号。\n示例：{author}/[{author}] {comic_title}({comic_id})/{order} - {chapter_title}";

            let state_cover = state.clone();
            let state_config_dir = state.clone();

            dialog.title("配置").width(px(560.)).child(
                div().v_flex().gap_1()
                    .child(Label::new("下载格式").id("settings-section-format"))
                    .child(div().h_flex().gap_1().children(format_buttons))
                    .child(Label::new("下载速度").id("settings-section-speed").mt(px(6.)))
                    // 单位放在输入框后面，不再写进标签括号里。
                    .child(settings_input_row2_unit(
                        "章节并发数", &chapter_input,
                        "每个章节下载完成后休息", &chapter_interval_input, "秒",
                    ))
                    .child(settings_input_row2_unit(
                        "图片并发数", &img_input,
                        "每张图片下载完成后休息", &img_interval_input, "秒",
                    ))
                    .child(settings_input_row_unit(
                        "下载整个收藏夹时，每处理完一个收藏夹中的漫画后休息",
                        &favorite_interval_input, "秒",
                    ))
                    .child(settings_input_row_unit(
                        "更新库存时，每处理完一个已下载的漫画后休息",
                        &update_interval_input, "秒",
                    ))
                    .child(Label::new("代理类型").id("settings-section-proxy").mt(px(6.)))
                    .child(div().h_flex().gap_1().children(proxy_buttons))
                    .child(settings_input_row2(
                        "代理主机", &proxy_host_input,
                        "代理端口", &proxy_port_input,
                    ))
                    .child(Label::new("目录").id("settings-section-dirs").mt(px(6.)))
                    .child(
                        div().h_flex().gap_1().items_center()
                            .child(Label::new("下载目录").id("settings-label-download-dir").w(px(90.)))
                            .child(Input::new(&download_input).flex_1())
                            .child({
                                let input = download_input.clone();
                                Button::new("pick-download-dir").compact().icon(IconName::Folder).tooltip("选择下载目录").on_click(move |_, window, cx| {
                                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                        set_input_value(&input, dir.display().to_string(), window, cx);
                                    }
                                })
                            }),
                    )
                    .child(
                        div().h_flex().gap_1().items_center()
                            .child(Label::new("导出目录").id("settings-label-export-dir").w(px(90.)))
                            .child(Input::new(&export_input).flex_1())
                            .child({
                                let input = export_input.clone();
                                Button::new("pick-export-dir").compact().icon(IconName::Folder).tooltip("选择导出目录").on_click(move |_, window, cx| {
                                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                        set_input_value(&input, dir.display().to_string(), window, cx);
                                    }
                                })
                            }),
                    )
                    .child(
                        div().h_flex().gap_1().items_center().mt(px(6.))
                            .child(Label::new("下载目录格式").id("settings-section-dirfmt"))
                            .child(
                                Button::new("dir-fmt-help")
                                    .compact()
                                    .icon(IconName::CircleQuestionMark)
                                    .tooltip(dir_fmt_tip),
                            ),
                    )
                    .child(Input::new(&dir_fmt_input).w_full())
                    .child(Label::new("其他").id("settings-section-other").mt(px(6.)))
                    .child(
                        div().h_flex().gap_2().items_center()
                            .child(Switch::new("download-cover")
                                .checked(download_cover)
                                .label("下载封面")
                                .on_click(move |_, _, cx| {
                                    state_cover.update(cx, |s, cx| {
                                        s.config_should_download_cover = !s.config_should_download_cover;
                                        s.persist_config(cx);
                                    });
                                })),
                    )
                    .child(Label::new("外观").id("settings-section-theme").mt(px(6.)))
                    .child(
                        div().h_flex().gap_1()
                            .child(Button::new("theme-system").compact().icon(IconName::Monitor).tooltip("跟随系统").selected(pref == ThemePref::System)
                                .on_click({
                                    let state = state.clone();
                                    move |_, window, cx| {
                                    crate::theme::apply(ThemePref::System, Some(window), cx);
                                    state.update(cx, |s, cx| { s.theme_pref = ThemePref::System; s.persist_config(cx); });
                                    }
                                }))
                            .child(Button::new("theme-light").compact().icon(IconName::Sun).tooltip("浅色").selected(pref == ThemePref::Light)
                                .on_click({
                                    let state = state.clone();
                                    move |_, _, cx| {
                                    crate::theme::apply(ThemePref::Light, None, cx);
                                    state.update(cx, |s, cx| { s.theme_pref = ThemePref::Light; s.persist_config(cx); });
                                    }
                                }))
                            .child(Button::new("theme-dark").compact().icon(IconName::Moon).tooltip("深色").selected(pref == ThemePref::Dark)
                                .on_click({
                                    let state = state.clone();
                                    move |_, _, cx| {
                                    crate::theme::apply(ThemePref::Dark, None, cx);
                                    state.update(cx, |s, cx| { s.theme_pref = ThemePref::Dark; s.persist_config(cx); });
                                    }
                                })),
                    )
                    .child(
                        div().h_flex().gap_1().mt(px(6.)).justify_end()
                            .child(Button::new("open-config-dir").compact().icon(IconName::FolderOpen).tooltip("打开配置目录").on_click(move |_, _, cx| {
                                state_config_dir.update(cx, |s, cx| {
                                    let core = s.core();
                                    let result = picadowner_core::service::show_config_in_file_manager(core);
                                    if let Err(err) = result {
                                        s.set_error("打开配置目录失败", err.err_message, cx);
                                    }
                                });
                            })),
                    ),
            )
        });
    }

    fn open_about(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.open_dialog(cx, |dialog, _, _| {
            dialog
                .title("关于")
                .child("picadowner - 哔咔漫画多线程下载器（Rust + GPUI 版）")
                .child("本工具仅作学习、研究、交流使用。")
        });
    }

    fn open_logs(&self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let enable_file_logger = state.read(cx).config_enable_file_logger;
        window.open_dialog(cx, move |dialog, _, cx| {
            let logs = state
                .read(cx)
                .logs
                .iter()
                .rev()
                .take(200)
                .map(|log| format!("{} [{:?}] {:?}", log.timestamp, log.level, log.fields))
                .collect::<Vec<_>>();
            let state_switch = state.clone();
            dialog.title("日志").child(
                div().v_flex().gap_2()
                    // 旧 Tauri 版 LogDialog.vue：文件日志开关放在日志对话框顶部。
                    .child(
                        div().h_flex().gap_2().items_center().child(
                            Switch::new("enable-file-logger")
                                .checked(enable_file_logger)
                                .label("输出文件日志")
                                .on_click(move |_, _, cx| {
                                    state_switch.update(cx, |s, cx| {
                                        s.config_enable_file_logger = !s.config_enable_file_logger;
                                        s.persist_config(cx);
                                    });
                                }),
                        ),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .children(logs.into_iter().map(|line| Label::new(line))),
                    ),
            )
        });
    }

    fn load_image(&self, url: String, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let images = state.read(cx).images.clone();
        let started = images.update(cx, |cache, cx| {
            let started = cache.begin_load(url.clone());
            if started {
                cx.notify();
            }
            started
        });
        if !started {
            return;
        }
        let core = state.read(cx).core();
        cx.spawn(async move |_, cx| {
            let result = picadowner_core::service::fetch_image(core, url.clone()).await;
            let image = result.ok().and_then(|(bytes, format)| {
                let format = gpu_image_format(&format)?;
                Some(Arc::new(Image::from_bytes(format, bytes)))
            });
            let _ = images.update(cx, |cache, cx| {
                cache.finish_load(&url, image);
                cx.notify();
            });
        })
        .detach();
    }

    /// 把图片缓存中的封面渲染为卡片图；加载中/失败时用居中图标占位。
    fn cover_image_element(
        &self,
        cx: &Context<Self>,
        id: String,
        cached: Option<Arc<Image>>,
        width: f32,
        height: f32,
    ) -> AnyElement {
        let bg = cx.theme().muted;
        if let Some(image) = cached {
            img(image)
                .id(id)
                .w(px(width))
                .h(px(height))
                .with_fallback(move || cover_placeholder(width, height, bg, false))
                .into_any_element()
        } else {
            cover_placeholder(width, height, bg, true)
        }
    }

    fn cover(
        &self,
        cx: &mut Context<Self>,
        id: String,
        url: String,
        width: f32,
        height: f32,
    ) -> AnyElement {
        let images = self.state.read(cx).images.clone();
        let cached = images.read(cx).get(&url);
        if cached.is_none() {
            self.load_image(url.clone(), cx);
        }
        self.cover_image_element(cx, id, cached, width, height)
    }

    /// 本地库存封面：直接从磁盘读取已下载的封面文件，不走网络。
    fn local_cover(
        &self,
        cx: &mut Context<Self>,
        id: String,
        cover_path: Option<PathBuf>,
        fallback_url: String,
        width: f32,
        height: f32,
    ) -> AnyElement {
        let Some(path) = cover_path else {
            return self.cover(cx, id, fallback_url, width, height);
        };
        if !path.exists() {
            return self.cover(cx, id, fallback_url, width, height);
        }
        let key = format!("file:{}", path.display());
        let images = self.state.read(cx).images.clone();
        let cached = images.read(cx).get(&key);
        if cached.is_none() {
            self.load_local_image(key.clone(), path, cx);
        }
        self.cover_image_element(cx, id, cached, width, height)
    }

    fn load_local_image(&self, key: String, path: PathBuf, cx: &mut Context<Self>) {
        let images = self.state.read(cx).images.clone();
        let started = images.update(cx, |cache, cx| {
            let started = cache.begin_load(key.clone());
            if started {
                cx.notify();
            }
            started
        });
        if !started {
            return;
        }
        let format = local_image_format(&path);
        cx.spawn(async move |_, cx| {
            let image = format
                .and_then(|format| std::fs::read(&path).ok().map(|bytes| (format, bytes)))
                .map(|(format, bytes)| Arc::new(Image::from_bytes(format, bytes)));
            let _ = images.update(cx, |cache, cx| {
                cache.finish_load(&key, image);
                cx.notify();
            });
        })
        .detach();
    }

    fn comic_card(
        &self,
        cx: &mut Context<Self>,
        key: String,
        comic_id: String,
        title: String,
        author: String,
        categories: Vec<String>,
        cover_url: String,
        is_downloaded: bool,
        download_dir: Option<PathBuf>,
    ) -> AnyElement {
        let pick_id = comic_id.clone();
        let title_id = comic_id.clone();
        let download_id = comic_id.clone();

        let mut actions = Vec::new();
        if is_downloaded {
            if let Some(dir) = download_dir {
                let dir_string = dir.to_string_lossy().into_owned();
                actions.push(
                    Button::new(format!("open-comic-dir-{key}"))
                        .icon(IconName::FolderOpen)
                        .tooltip("打开下载目录")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let dir_string = dir_string.clone();
                            this.run_core_sync(
                                cx,
                                move |core| {
                                    picadowner_core::service::show_path_in_file_manager(
                                        core,
                                        &dir_string,
                                    )
                                },
                                "已打开目录",
                            )
                        })),
                );
            }
        }
        actions.push(
            Button::new(format!("download-comic-{key}"))
                .primary()
                .icon(IconName::Download)
                .tooltip("一键下载所有章节")
                .on_click(cx.listener(move |this, _, _, cx| {
                    let download_id = download_id.clone();
                    this.run_core_async(
                        cx,
                        move |core| {
                            picadowner_core::service::download_comic(core, download_id)
                        },
                        "已创建所有章节的下载任务",
                    )
                })),
        );

        // 与旧 Tauri 版 ComicCard.vue 一致：整张卡片是一个带边框的圆角容器，
        // 封面与文字在同一张卡片内，不再用 Button 包裹封面导致出现横条框/割裂感。
        let border = cx.theme().border;
        let hover_bg = cx.theme().accent;
        div()
            .id(format!("comic-card-{key}"))
            .p_1()
            .rounded(px(8.))
            .border_1()
            .border_color(border)
            .bg(cx.theme().background)
            .hover(|style| style.bg(hover_bg))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    // 封面本身可点，但不再套 Button（避免按钮边框形成横条）
                    .child(
                        div()
                            .id(format!("cover-button-{key}"))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.pick_comic(pick_id.clone(), cx)
                            }))
                            .child(self.cover(
                                cx,
                                format!("cover-image-{key}"),
                                cover_url,
                                88.0,
                                118.0,
                            )),
                    )
                    .child(
                        div().v_flex().flex_1().min_w_0().gap_1().child(
                            div()
                                .id(format!("title-button-{key}"))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.pick_comic(title_id.clone(), cx)
                                }))
                                .child(
                                    Label::new(title)
                                        .id(format!("title-label-{key}"))
                                        .line_clamp(2)
                                        .w_full(),
                                ),
                        )
                        .child(
                            Label::new(format!("作者：{author}"))
                                .id(format!("author-label-{key}"))
                                .text_color(cx.theme().danger),
                        )
                        .child(
                            Label::new(format!("分类：{}", categories.join(", ")))
                                .id(format!("category-label-{key}"))
                                .line_clamp(1)
                                .w_full()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(div().h_flex().gap_2().mt_auto().children(actions)),
                    ),
            )
            .into_any_element()
    }

    fn render_search(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let keyword = self.state.read(cx).keyword.clone();
        let (docs, page, pages) = self
            .state
            .read(cx)
            .search
            .as_ref()
            .map(|r| {
                (
                    r.docs.clone(),
                    r.page.max(1) as usize,
                    r.pages.max(1) as usize,
                )
            })
            .unwrap_or_default();
        let mut cards = Vec::new();
        for comic in docs {
            cards.push(self.comic_card(
                cx,
                format!("search-{}", comic.id),
                comic.id.clone(),
                comic.title.clone(),
                comic.author.clone(),
                comic.categories.clone(),
                thumb_url(&comic.thumb),
                comic.is_downloaded,
                Some(comic.comic_download_dir.clone()),
            ));
        }
        let sort_index = self.state.read(cx).search_sort;
        let comic_id_input = self.state.read(cx).comic_id_input.clone();
        let mut sort_buttons = Vec::new();
        for (index, label) in ["新到旧", "旧到新", "最多爱心", "最多指名"]
            .into_iter()
            .enumerate()
        {
            sort_buttons.push(
                Button::new(format!("search-sort-{index}"))
                    .label(label)
                    .selected(index == sort_index)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_search_sort(index, cx)
                    })),
            );
        }

        div()
            .v_flex()
            .gap_1()
            .p_2()
            .overflow_y_scrollbar()
            .child(
                div().h_flex().gap_2()
                    .child(Input::new(&keyword).flex_1())
                    .child(
                        Button::new("search-button")
                            .primary()
                            .compact()
                            .icon(IconName::Search)
                            .tooltip("搜索漫画")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.update(cx, |s, cx| {
                                    s.search_page = 1;
                                    cx.notify();
                                });
                                this.search(cx);
                            })),
                    ),
            )
            .child(div().h_flex().gap_1().children(sort_buttons))
            .child(
                div().h_flex().gap_2()
                    .child(Input::new(&comic_id_input).flex_1())
                    .child(
                        Button::new("open-comic-by-id")
                            .compact()
                            .icon(IconName::ArrowRight)
                            .tooltip("按漫画 ID 打开章节详情")
                            .on_click(cx.listener(|this, _, _, cx| this.pick_comic_from_input(cx))),
                    ),
            )
            .children(cards)
            .child(
                div().h_flex().justify_center().py_1().child(
                    Pagination::new("search-pagination")
                        .current_page(page)
                        .total_pages(pages)
                        .on_click(cx.listener(|this, page: &usize, _, cx| {
                            this.set_search_page(*page, cx)
                        })),
                ),
            )
    }

    fn render_favorite(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (docs, page, pages) = self
            .state
            .read(cx)
            .favorite
            .as_ref()
            .map(|r| {
                (
                    r.docs.clone(),
                    r.page.max(1) as usize,
                    r.pages.max(1) as usize,
                )
            })
            .unwrap_or_default();
        let mut cards = Vec::new();
        for comic in docs {
            cards.push(self.comic_card(
                cx,
                format!("fav-{}", comic.id),
                comic.id.clone(),
                comic.title.clone(),
                comic.author.clone(),
                comic.categories.clone(),
                thumb_url(&comic.thumb),
                comic.is_downloaded,
                Some(comic.comic_download_dir.clone()),
            ));
        }
        let sort_index = self.state.read(cx).favorite_sort;
        let mut sort_buttons = Vec::new();
        for (index, label) in ["新到旧", "旧到新"].into_iter().enumerate() {
            sort_buttons.push(
                Button::new(format!("fav-sort-{index}"))
                    .label(label)
                    .selected(index == sort_index)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_favorite_sort(index, cx)
                    })),
            );
        }
        // 与旧 Tauri 版 FavoritePane.vue 一致：排序方式与"下载整个收藏夹"
        // 在同一行，加载按钮也并入该行，不再各自独占一行。
        div()
            .v_flex()
            .gap_1()
            .p_2()
            .overflow_y_scrollbar()
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .children(sort_buttons)
                    .child(
                        Button::new("fav-load")
                            .compact()
                            .icon(IconName::RefreshCw)
                            .tooltip("重新读取当前账号的收藏夹列表")
                            .on_click(cx.listener(|this, _, _, cx| this.load_favorite(cx))),
                    )
                    .child(
                        Button::new("fav-download-all")
                            .compact()
                            .icon(IconName::Download)
                            .tooltip("下载整个收藏夹：下载所有漫画的全部章节，已下载章节会自动跳过")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_core_async(
                                    cx,
                                    |core| picadowner_core::service::download_all_favorites(core),
                                    "已开始下载收藏夹",
                                )
                            })),
                    ),
            )
            .children(cards)
            .child(
                div().h_flex().justify_center().py_1().child(
                    Pagination::new("favorite-pagination")
                        .current_page(page)
                        .total_pages(pages)
                        .on_click(cx.listener(|this, page: &usize, _, cx| {
                            this.set_favorite_page(*page, cx)
                        })),
                ),
            )
    }

    fn render_rank(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let docs = self
            .state
            .read(cx)
            .rank
            .as_ref()
            .map(|r| r.to_vec())
            .unwrap_or_default();
        let mut cards = Vec::new();
        for comic in docs {
            cards.push(self.comic_card(
                cx,
                format!("rank-{}", comic.id),
                comic.id.clone(),
                comic.title.clone(),
                comic.author.clone(),
                comic.categories.clone(),
                thumb_url(&comic.thumb),
                comic.is_downloaded,
                Some(comic.comic_download_dir.clone()),
            ));
        }
        let rank_index = self.state.read(cx).rank_type;
        let mut rank_tabs = Vec::new();
        for (index, label) in ["过去24小时", "过去7天", "过去30天"]
            .into_iter()
            .enumerate()
        {
            rank_tabs.push(
                Button::new(format!("rank-type-{index}"))
                    .label(label)
                    .selected(index == rank_index)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_rank_type(index, cx)
                    })),
            );
        }
        div()
            .v_flex()
            .gap_1()
            .p_2()
            .overflow_y_scrollbar()
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .children(rank_tabs)
                    .child(
                        Button::new("rank-load")
                            .compact()
                            .icon(IconName::RefreshCw)
                            .tooltip("刷新当前榜单")
                            .on_click(cx.listener(|this, _, _, cx| this.load_rank(cx))),
                    ),
            )
            .children(cards)
    }

    fn render_chapter(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(comic) = self.state.read(cx).picked.clone() else {
            return div()
                .p_2()
                .child(Label::new("请先进行漫画搜索"))
                .into_any_element();
        };
        let checked = self.state.read(cx).checked_chapters.clone();
        let progresses = self.state.read(cx).progresses.clone();

        let mut rows = Vec::new();
        for chapter in &comic.chapter_infos {
            let id = chapter.chapter_id.clone();
            let is_checked = checked.contains(&id);
            let busy = progresses
                .iter()
                .find(|p| p.chapter_id == id)
                .map(|p| is_busy(p.state))
                .unwrap_or(false);
            let disabled = chapter.is_downloaded == Some(true) || busy;
            let label = format!(
                "{}{}",
                chapter.chapter_title,
                if chapter.is_downloaded == Some(true) {
                    " (已下载)"
                } else if busy {
                    " (下载中)"
                } else {
                    ""
                }
            );
            rows.push(
                div().w(px(220.)).child(
                    Checkbox::new(format!("chapter-{}", id))
                        .label(label)
                        .checked(is_checked)
                        .disabled(disabled)
                        .on_change(cx.listener(move |this, value, _, cx| {
                            let state = this.state.clone();
                            let id = id.clone();
                            let checked_value = *value;
                            state.update(cx, |s, cx| {
                                if checked_value {
                                    if !s.checked_chapters.contains(&id) {
                                        s.checked_chapters.push(id);
                                    }
                                } else {
                                    s.checked_chapters.retain(|x| x != &id);
                                }
                                cx.notify();
                            });
                        })),
                ),
            );
        }

        let comic_for_download = comic.clone();
        let cover = self.cover(
            cx,
            format!("chapter-cover-{}", comic.id),
            image_url(&comic.thumb.file_server, &comic.thumb.path),
            96.0,
            128.0,
        );
        let comic_title = comic.title.clone();
        let author = comic.author.clone();
        let categories = comic.categories.clone();
        let open_dir = comic.comic_download_dir.clone();
        let open_state = self.state.clone();

        div()
            .v_flex()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(
                div().h_flex().gap_2().child(
                    Button::new("chapter-refresh")
                        .compact()
                        .icon(IconName::RefreshCw)
                        .tooltip("重新加载章节列表")
                        .on_click(cx.listener(|this, _, _, cx| {
                            let id = this
                                .state
                                .read(cx)
                                .picked
                                .as_ref()
                                .map(|c| c.id.clone())
                                .unwrap_or_default();
                            this.pick_comic(id, cx);
                        })),
                )
                .child(
                    Button::new("chapter-download-checked")
                        .primary()
                        .compact()
                        .icon(IconName::Download)
                        .tooltip("下载勾选章节")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            let comic = comic_for_download.clone();
                            let ids = state.read(cx).checked_chapters.clone();
                            let progresses = state.read(cx).progresses.clone();
                            for id in ids {
                                let chapter = comic.chapter_infos.iter().find(|c| c.chapter_id == id);
                                if chapter.map(|c| c.is_downloaded == Some(true)).unwrap_or(true) {
                                    continue;
                                }
                                let busy = progresses
                                    .iter()
                                    .find(|p| p.chapter_id == id)
                                    .map(|p| is_busy(p.state))
                                    .unwrap_or(false);
                                if busy {
                                    continue;
                                }
                                let core = state.read(cx).core();
                                let _ = picadowner_core::service::create_download_task(
                                    core,
                                    comic.clone(),
                                    id,
                                );
                            }
                            state.update(cx, |s, cx| s.set_status("已创建下载任务", cx));
                        })),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(div().h_flex().flex_wrap().gap_2().children(rows)),
            )
            .child(
                div().h_flex().gap_3().p_2().child(cover).child(
                    div().v_flex().flex_1().min_w_0().gap_1()
                        .child(
                            Label::new(comic_title)
                                .id("chapter-comic-title")
                                .line_clamp(2)
                                .w_full(),
                        )
                        .child(
                            Label::new(format!("作者：{author}"))
                                .id("chapter-comic-author")
                                .text_color(cx.theme().danger),
                        )
                        .child(
                            Label::new(format!("分类：{}", categories.join(", ")))
                                .id("chapter-comic-categories")
                                .line_clamp(1)
                                .w_full()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .when_some(open_dir, |this, dir| {
                            let dir_string = dir.to_string_lossy().into_owned();
                            let open_state = open_state.clone();
                            this.child(
                                Button::new("chapter-open-dir")
                                    .compact()
                                    .icon(IconName::FolderOpen)
                                    .tooltip("打开下载目录")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        let core = open_state.read(cx).core();
                                        let _ = picadowner_core::service::show_path_in_file_manager(
                                            core,
                                            &dir_string,
                                        );
                                    })),
                            )
                        }),
                ),
            )
            .into_any_element()
    }

    /// 导出单本漫画（库存卡片上的 cbz/pdf 按钮）。
    fn export_comic(&self, comic_id: String, cbz: bool, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let Some(comic) = state
            .read(cx)
            .downloaded
            .iter()
            .find(|c| c.id == comic_id)
            .cloned()
        else {
            return;
        };
        let core = state.read(cx).core();
        let result = if cbz {
            picadowner_core::service::export_cbz(core, comic)
        } else {
            picadowner_core::service::export_pdf(core, comic)
        };
        let _ = state.update(cx, |s, cx| match result {
            Ok(()) => s.set_status(if cbz { "CBZ 导出完成" } else { "PDF 导出完成" }, cx),
            Err(err) => s.set_error("导出失败", err.err_message, cx),
        });
    }

    fn export_checked(&self, cx: &mut Context<Self>, cbz: bool) {
        let state = self.state.clone();
        let checked = state.read(cx).checked_downloaded.clone();
        let comics = state
            .read(cx)
            .downloaded
            .iter()
            .filter(|c| checked.contains(&c.id))
            .cloned()
            .collect::<Vec<_>>();
        if comics.is_empty() {
            state.update(cx, |s, cx| s.set_error("导出失败", "请先勾选漫画", cx));
            return;
        }
        for comic in comics {
            let core = state.read(cx).core();
            let result = if cbz {
                picadowner_core::service::export_cbz(core, comic)
            } else {
                picadowner_core::service::export_pdf(core, comic)
            };
            let _ = state.update(cx, |s, cx| match result {
                Ok(()) => s.set_status(if cbz { "CBZ 导出完成" } else { "PDF 导出完成" }, cx),
                Err(err) => s.set_error("导出失败", err.err_message, cx),
            });
        }
    }

    fn render_downloaded(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // 旧 Tauri 版 DownloadedPane.vue 在前端每页显示 20 条。
        let all_comics = self.state.read(cx).downloaded.clone();
        let per_page = 20usize;
        let pages = (all_comics.len() + per_page - 1) / per_page;
        let page = self.state.read(cx).downloaded_page.clamp(1, pages.max(1));
        let comics = all_comics
            .into_iter()
            .skip((page - 1) * per_page)
            .take(per_page)
            .collect::<Vec<_>>();
        let checked = self.state.read(cx).checked_downloaded.clone();
        let export_input = self.state.read(cx).config_export_dir.clone();
        let mut rows = Vec::new();
        for comic in comics {
            let id = comic.id.clone();
            let is_checked = checked.contains(&id);
            // 与旧 Tauri 版 DownloadedComicCard.vue 一致：卡片带边框，
            // 勾选框在封面旁，底部是 打开目录/导出cbz/导出pdf 三个操作。
            let pick_id = id.clone();
            let title_id = id.clone();
            let check_id = id.clone();
            let dir = comic.comic_download_dir.clone();
            let dir_string = dir
                .as_ref()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default();
            let open_dir_string = dir_string.clone();
            let export_cbz_id = id.clone();
            let export_pdf_id = id.clone();
            let card = div()
                .id(format!("downloaded-card-{}", id))
                .p_1()
                .rounded(px(8.))
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        // 旧 Tauri 版 DownloadedComicCard.vue：复选框叠加在封面左上角。
                        .child(
                            div().relative().w(px(88.)).h(px(118.)).flex_shrink_0().child(
                                div()
                                    .id(format!("downloaded-cover-{}", id))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pick_comic(pick_id.clone(), cx)
                                    }))
                                    .child(self.local_cover(
                                        cx,
                                        format!("downloaded-cover-img-{}", id),
                                        comic.get_cover_path().ok(),
                                        image_url(&comic.thumb.file_server, &comic.thumb.path),
                                        88.0,
                                        118.0,
                                    )),
                            )
                            .child(
                                div().absolute().top(px(4.)).left(px(4.))
                                    .bg(cx.theme().background)
                                    .rounded(px(3.))
                                    .child(
                                        Checkbox::new(format!("downloaded-check-{}", id))
                                            .checked(is_checked)
                                            .on_change(cx.listener(move |this, value, _, cx| {
                                                let state = this.state.clone();
                                                let id = check_id.clone();
                                                let checked_value = *value;
                                                state.update(cx, |s, cx| {
                                                    if checked_value {
                                                        if !s.checked_downloaded.contains(&id) {
                                                            s.checked_downloaded.push(id);
                                                        }
                                                    } else {
                                                        s.checked_downloaded.retain(|x| x != &id);
                                                    }
                                                    cx.notify();
                                                });
                                            })),
                                    ),
                            ),
                        )
                        .child(
                            div().v_flex().flex_1().min_w_0().gap_1().child(
                                div()
                                    .id(format!("downloaded-title-{}", id))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pick_comic(title_id.clone(), cx)
                                    }))
                                    .child(
                                        Label::new(comic.title.clone())
                                            .id(format!("downloaded-title-label-{}", id))
                                            .line_clamp(2)
                                            .w_full(),
                                    ),
                            )
                            .child(
                                Label::new(format!("作者：{}", comic.author))
                                    .id(format!("downloaded-author-{}", id))
                                    .text_color(cx.theme().danger),
                            )
                            .child(
                                Label::new(format!("分类：{}", comic.categories.join(", ")))
                                    .id(format!("downloaded-cat-{}", id))
                                    .line_clamp(1)
                                    .w_full()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div().h_flex().gap_2().mt_auto()
                                    .child(
                                        Button::new(format!("downloaded-open-dir-{}", id))
                                            .compact()
                                            .icon(IconName::FolderOpen)
                                            .tooltip("打开下载目录")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if dir_string.is_empty() {
                                                    return;
                                                }
                                                let d = open_dir_string.clone();
                                                this.run_core_sync(cx, move |core| {
                                                    picadowner_core::service::show_path_in_file_manager(core, &d)
                                                }, "已打开目录");
                                            })),
                                    )
                                    .child(
                                        Button::new(format!("downloaded-export-cbz-{}", id))
                                            .compact()
                                            .icon(IconName::FileArchive)
                                            .tooltip("导出 CBZ")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.export_comic(export_cbz_id.clone(), true, cx)
                                            })),
                                    )
                                    .child(
                                        Button::new(format!("downloaded-export-pdf-{}", id))
                                            .compact()
                                            .icon(IconName::FileText)
                                            .tooltip("导出 PDF")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.export_comic(export_pdf_id.clone(), false, cx)
                                            })),
                                    ),
                            ),
                        ),
                );
            rows.push(card);
        }
        div()
            .v_flex()
            .gap_1()
            .p_2()
            .overflow_y_scrollbar()
            .child(
                div().h_flex().gap_2()
                    .child(Label::new("导出目录"))
                    .child(Input::new(&export_input).flex_1())
                    .child({
                        let input = export_input.clone();
                        Button::new("pick-export-dir-main").compact().icon(IconName::Folder).tooltip("选择导出目录").on_click(cx.listener(
                            move |_, _, window, cx| {
                                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                    set_input_value(&input, dir.display().to_string(), window, cx);
                                }
                            },
                        ))
                    })
                    .child({
                        let input = export_input.clone();
                        Button::new("open-export-dir-main").compact().icon(IconName::FolderOpen).tooltip("打开导出目录").on_click(cx.listener(
                            move |this, _, _, cx| {
                                let dir = input.read(cx).value().to_string();
                                this.run_core_sync(cx, move |core| {
                                    picadowner_core::service::show_path_in_file_manager(core, &dir)
                                }, "已打开导出目录");
                            },
                        ))
                    }),
            )
            // 与旧 Tauri 版 DownloadedPane.vue 一致：
            // 第一行 导出目录 + 更新库存；第二行 提示 + 右对齐的导出按钮；再往下是卡片列表。
            .child(
                div().h_flex().gap_2()
                    .child(
                        Button::new("downloaded-refresh")
                            .compact()
                            .icon(IconName::RefreshCw)
                            .tooltip("刷新本地库存")
                            .on_click(cx.listener(|this, _, _, cx| this.load_downloaded(cx))),
                    )
                    .child(
                        Button::new("downloaded-update")
                            .compact()
                            .icon(IconName::Database)
                            .tooltip("更新已下载漫画")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_core_async(
                                    cx,
                                    |core| {
                                        picadowner_core::service::update_downloaded_comics(core)
                                    },
                                    "已开始更新库存",
                                )
                            })),
                    ),
            )
            .child(
                div().h_flex().gap_2().items_center()
                    .child(Label::new("勾选后导出"))
                    .child(
                        div().h_flex().gap_1().ml_auto()
                            .child(
                                Button::new("export-cbz-checked")
                                    .primary()
                                    .compact()
                                    .icon(IconName::FileArchive)
                                    .label("cbz")
                                    .on_click(cx.listener(|this, _, _, cx| this.export_checked(cx, true))),
                            )
                            .child(
                                Button::new("export-pdf-checked")
                                    .primary()
                                    .compact()
                                    .icon(IconName::FileText)
                                    .label("pdf")
                                    .on_click(cx.listener(|this, _, _, cx| this.export_checked(cx, false))),
                            ),
                    ),
            )
            .children(rows)
            .child(
                div().h_flex().justify_center().py_1().child(
                    Pagination::new("downloaded-pagination")
                        .current_page(page)
                        .total_pages(pages)
                        .on_click(cx.listener(|this, page: &usize, _, cx| {
                            this.set_downloaded_page(*page, cx)
                        })),
                ),
            )
    }

    fn render_progresses(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<ProgressItem> = self.state.read(cx).progresses.clone();
        let tab = self.state.read(cx).progress_tab;
        let batch = self.state.read(cx).batch_status.clone();
        let filtered = items
            .into_iter()
            .filter(|item| match tab {
                0 => !matches!(
                    item.state,
                    DownloadTaskState::Completed | DownloadTaskState::Cancelled
                ),
                1 => item.state == DownloadTaskState::Completed,
                _ => false,
            })
            .collect::<Vec<_>>();

        let mut rows = Vec::new();
        for item in filtered {
            let id = item.chapter_id.clone();
            let ratio = if item.total == 0 {
                0.0_f32
            } else {
                item.downloaded as f32 / item.total as f32
            };
            let percent = (ratio * 100.0).round() as u32;
            let pause_id = id.clone();
            let resume_id = id.clone();
            let cancel_id = id.clone();
            rows.push(
                div().v_flex().gap_1().child(
                    Label::new(format!(
                        "{} - {} [{}] {}% ({}/{}){}",
                        item.comic_title,
                        item.chapter_title,
                        state_label(item.state),
                        percent,
                        item.downloaded,
                        item.total,
                        if item.sleeping_sec > 0 {
                            format!(" 将在{}秒后继续下载", item.sleeping_sec)
                        } else {
                            String::new()
                        }
                    ))
                    .id(format!("progress-label-{}", id))
                    .w_full()
                    .line_clamp(1),
                )
                .child(
                    div().h(px(6.)).w_full().bg(cx.theme().muted).child(
                        div().h_full().w(px((ratio * 240.0).max(0.0))).bg(cx.theme().primary),
                    ),
                )
                .child(
                    div().h_flex().gap_2()
                        .child(Button::new(format!("pause-{}", pause_id)).compact().icon(IconName::Pause).tooltip("暂停").on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            let core = state.read(cx).core();
                            let result = picadowner_core::service::pause_download_task(core, pause_id.clone());
                            let _ = state.update(cx, |s, cx| match result {
                                Ok(()) => s.set_status("已暂停", cx),
                                Err(err) => s.set_error("暂停失败", err.err_message, cx),
                            });
                        })))
                        .child(Button::new(format!("resume-{}", resume_id)).compact().icon(IconName::Play).tooltip("继续").on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            let core = state.read(cx).core();
                            let result = picadowner_core::service::resume_download_task(core, resume_id.clone());
                            let _ = state.update(cx, |s, cx| match result {
                                Ok(()) => s.set_status("已继续", cx),
                                Err(err) => s.set_error("继续失败", err.err_message, cx),
                            });
                        })))
                        .child(Button::new(format!("cancel-{}", cancel_id)).compact().icon(IconName::CircleX).tooltip("取消").on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            let core = state.read(cx).core();
                            let result = picadowner_core::service::cancel_download_task(core, cancel_id.clone());
                            let _ = state.update(cx, |s, cx| match result {
                                Ok(()) => s.set_status("已取消", cx),
                                Err(err) => s.set_error("取消失败", err.err_message, cx),
                            });
                        }))),
                ),
            );
        }

        div()
            .v_flex()
            .gap_1()
            .p_2()
            .overflow_y_scrollbar()
            .when(tab == 2, |this| this.child(Label::new(batch)))
            .children(rows)
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 把状态更新入队的应用内通知推送到窗口（右下角，最多 3 条），
        // 完全替代旧版菜单栏上方那行突兀的状态/错误文字。
        let toasts = self
            .state
            .update(cx, |s, _cx| std::mem::take(&mut s.pending_toasts));
        for toast in toasts {
            let note = match toast.kind {
                ToastKind::Success => Notification::success(toast.message),
                ToastKind::Error => Notification::error(toast.message),
            }
            .placement(Anchor::BottomRight);
            window.push_notification(note, cx);
        }

        let (speed, profile, token_input, download_input, tab, progress_tab) = {
            let state = self.state.read(cx);
            (
                state.speed.clone(),
                state.profile.clone(),
                state.token_input.clone(),
                state.config_download_dir.clone(),
                state.tab,
                state.progress_tab,
            )
        };

        let mut identity = Vec::new();
        if let Some(profile) = &profile {
            let initial = profile.name.chars().next().unwrap_or('?').to_string();
            let avatar = avatar_url(profile);
            let images = self.state.read(cx).images.clone();
            let cached = images.read(cx).get(&avatar);
            if cached.is_none() {
                self.load_image(avatar.clone(), cx);
            }
            let avatar_element = if let Some(image) = cached {
                img(image)
                    .id("user-avatar")
                    .size(px(32.))
                    .rounded_full_style(cx)
                    .with_fallback(move || {
                        div()
                            .size_full()
                            .rounded(px(16.))
                            .child(initial.clone())
                            .into_any_element()
                    })
                    .into_any_element()
            } else {
                div()
                    .size(px(32.))
                    .rounded(px(16.))
                    .child(initial)
                    .into_any_element()
            };
            identity.push(avatar_element);
            identity.push(Label::new(profile.name.clone()).into_any_element());
        } else {
            identity.push(Label::new("未登录").into_any_element());
        }

        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .flex()
            .flex_col()
            .child(
                div().h_flex().gap_2().p_2()
                    .child(Label::new("Authorization"))
                    .child(Input::new(&token_input).w(px(360.)))
                    .child(Button::new("apply-token").compact().icon(IconName::Check).tooltip("应用 token").on_click(cx.listener(|this, _, _, cx| this.apply_token(cx))))
                    .child(Button::new("login").primary().compact().icon(IconName::LogIn).tooltip("登录账号").on_click(cx.listener(|this, _, window, cx| this.open_login(window, cx))))
                    .child(div().h_flex().gap_2().ml_auto().children(identity)),
            )
            .child(
                div().flex().flex_1().min_h_0()
                    .child(
                        div().flex_1().min_w_0().flex().flex_col()
                            .child(
                                TabBar::new("main-tabs")
                                    .with_variant(TabVariant::Underline)
                                    .selected_index(tab)
                                    .on_click(cx.listener(|this, index: &usize, _, cx| this.set_tab(*index, cx)))
                                    .children(TABS.iter().map(|name| Tab::new().label(*name))),
                            )
                            .child(
                                div().flex_1().min_h_0().overflow_hidden().child(match tab {
                                    0 => self.render_search(cx).into_any_element(),
                                    1 => self.render_favorite(cx).into_any_element(),
                                    2 => self.render_rank(cx).into_any_element(),
                                    3 => self.render_downloaded(cx).into_any_element(),
                                    _ => self.render_chapter(cx),
                                }),
                            ),
                    )
                    .child(
                        div().flex_1().min_w_0().flex().flex_col()
                            .child(
                                div().h_flex().gap_2().p_2().items_center()
                                    .child(Label::new("下载列表").text_lg().font_weight(FontWeight::SEMIBOLD))
                                    .child(Label::new(speed).ml_auto())
                                    .child(Button::new("logs").compact().icon(IconName::ScrollText).tooltip("日志").on_click(cx.listener(|this, _, window, cx| this.open_logs(window, cx))))
                                    .child(Button::new("config").compact().icon(IconName::Settings).tooltip("配置").on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))))
                                    .child(Button::new("about").compact().icon(IconName::Info).tooltip("关于").on_click(cx.listener(|this, _, window, cx| this.open_about(window, cx)))),
                            )
                            .child(
                                TabBar::new("progress-tabs")
                                    .with_variant(TabVariant::Underline)
                                    .selected_index(progress_tab)
                                    .on_click(cx.listener(|this, index: &usize, _, cx| this.set_progress_tab(*index, cx)))
                                    .children(PROGRESS_TABS.iter().map(|name| Tab::new().label(*name))),
                            )
                            .child(
                                div().h_flex().gap_2().px_2().items_center()
                                    .child(Label::new("下载目录"))
                                    .child(Input::new(&download_input).flex_1())
                                    .child({
                                        let input = download_input.clone();
                                        Button::new("pick-main-download-dir").compact().icon(IconName::Folder).tooltip("选择下载目录").on_click(cx.listener(move |_, _, window, cx| {
                                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                                set_input_value(&input, dir.display().to_string(), window, cx);
                                            }
                                        }))
                                    })
                                    .child({
                                        let input = download_input.clone();
                                        Button::new("open-main-download-dir").compact().icon(IconName::FolderOpen).tooltip("打开下载目录").on_click(cx.listener(move |this, _, _, cx| {
                                            let dir = input.read(cx).value().to_string();
                                            this.run_core_sync(cx, move |core| {
                                                picadowner_core::service::show_path_in_file_manager(core, &dir)
                                            }, "已打开下载目录");
                                        }))
                                    }),
                            )
                            .child(div().flex_1().min_h_0().overflow_hidden().child(self.render_progresses(cx))),
                    ),
            )
    }
}
