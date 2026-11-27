use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Window};
use picadowner_core::config::ThemePref;

/// 把应用偏好映射到 gpui-component 主题。
/// ThemeMode 只有 Light/Dark，System 通过系统外观同步实现。
pub fn apply(pref: ThemePref, window: Option<&mut Window>, cx: &mut App) {
    match pref {
        ThemePref::System => Theme::sync_system_appearance(window, cx),
        ThemePref::Light => Theme::change(ThemeMode::Light, None, cx),
        ThemePref::Dark => Theme::change(ThemeMode::Dark, None, cx),
    }
}

/// 跟随系统档：监听窗口外观变化并实时同步主题。
pub fn observe_system_appearance(window: &mut Window, _cx: &mut App) {
    window
        .observe_window_appearance(|window, cx| Theme::sync_system_appearance(Some(window), cx))
        .detach();
}
