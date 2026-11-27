use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Window, rgb};
use picadowner_core::config::ThemePref;

/// 旧 Tauri 版 App.vue 的 naive-ui 主题覆写色值。
/// 主色 #DB547C，hover #E87D9A，pressed #B53C64。
fn pink(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// 把主色相关色板刷成粉色，覆盖明暗两套主题的强调色。
/// Theme::change 会重新装载当前模式的色板，因此必须在切换模式之后调用。
fn apply_pink_palette(cx: &mut App) {
    Theme::update(cx, |theme| {
        let colors = &mut theme.colors;
        colors.primary = pink(0xDB547C);
        colors.primary_hover = pink(0xE87D9A);
        colors.primary_active = pink(0xB53C64);
        colors.primary_foreground = pink(0xFFFFFF);
        // Button primary 用独立的 button_primary token，必须一起覆盖。
        colors.button_primary = pink(0xDB547C);
        colors.button_primary_hover = pink(0xE87D9A);
        colors.button_primary_active = pink(0xB53C64);
        colors.button_primary_foreground = pink(0xFFFFFF);
        // accent 用于选中态、Tab 高亮与链接等，跟随主色。
        colors.accent = pink(0xDB547C);
        colors.accent_foreground = pink(0xFFFFFF);
        // 旧版 Tauri：选中页签文字是粉色 (#DB547C)，悬停是浅粉 (#E87D9A)。
        // gpui-component 的 selected/hovered 都用 tab_active_foreground，取粉色。
        colors.tab_active = pink(0xFFDAE9);
        colors.tab_active_foreground = pink(0xDB547C);
        colors.list_active = pink(0xFFDAE9);
        colors.list_active_border = pink(0xDB547C);
        colors.selection = pink(0xFFDAE9);
        colors.link = pink(0xDB547C);
        colors.link_hover = pink(0xE87D9A);
        colors.link_active = pink(0xB53C64);
        colors.switch = pink(0xDB547C);
        // 焦点环与进度条同样用粉色。
        colors.ring = pink(0xDB547C);
        colors.progress_bar = pink(0xDB547C);
        theme.radius = gpui_kit::px(4.);
    });
}

/// 把应用偏好映射到 gpui-component 主题。
/// ThemeMode 只有 Light/Dark，System 通过系统外观同步实现。
pub fn apply(pref: ThemePref, window: Option<&mut Window>, cx: &mut App) {
    match pref {
        ThemePref::System => Theme::sync_system_appearance(window, cx),
        ThemePref::Light => Theme::change(ThemeMode::Light, None, cx),
        ThemePref::Dark => Theme::change(ThemeMode::Dark, None, cx),
    }
    apply_pink_palette(cx);
}

/// 跟随系统档：监听窗口外观变化并实时同步主题。
pub fn observe_system_appearance(window: &mut Window, _cx: &mut App) {
    window
        .observe_window_appearance(|window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
            apply_pink_palette(cx);
        })
        .detach();
}
