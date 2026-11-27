//! picadowner 的 GPUI 桌面入口。

// Windows 下 release 启动不弹控制台窗口；debug 保留控制台便于排查。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod state;
mod theme;
mod ui;

use gpui_kit::*;
use state::AppState;
use ui::RootView;

fn main() {
    // core 的网络与下载任务仍运行在 tokio 上；GUI 状态只在 GPUI 前台线程更新。
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("创建 tokio runtime 失败");
    let _runtime_guard = runtime.enter();

    gpui_kit::application()
        // AllAssets 嵌入完整 Lucide 图标集；默认 Assets 只含少量组件图标，
        // 我们用到的 FolderOpen/Download/RefreshCw 等会显示成空白。
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            // 分页等内置组件的按钮文案跟随界面语言（否则显示英文 Previous/Next）。
            gpui_kit::component::set_locale("zh-CN");
            gpui_kit::init(cx);

            gpui_kit::open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("Picadowner".into()),
                        ..Default::default()
                    }),
                    // 与原 Tauri 版 800×600 基本一致，略降高度让布局更紧凑。
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(120.0), px(120.0)),
                        size: size(px(800.0), px(560.0)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    window.set_window_title("Picadowner");
                    let (state, receiver) = AppState::new(window, cx).expect("初始化 core 失败");
                    let state = cx.new(|_| state);
                    bridge::start(state.clone(), receiver, cx);

                    // 启动时拉取用户信息；token 从密钥链或旧配置解析。
                    {
                        let entity = state.clone();
                        let core = entity.read(cx).core();
                        cx.spawn(async move |cx| {
                            let result = picadowner_core::service::get_user_profile(core).await;
                            let _ = entity.update(cx, |s, cx| match result {
                                Ok(profile) => {
                                    s.profile = Some(profile);
                                    cx.notify();
                                }
                                Err(err) => s.set_error("获取用户信息失败", err.err_message, cx),
                            });
                        })
                        .detach();
                    }

                    theme::apply(state.read(cx).theme_pref, Some(window), cx);
                    theme::observe_system_appearance(window, cx);
                    cx.new(|_| RootView::new(state.clone()))
                },
            )
            .expect("打开主窗口失败");
        });
}
