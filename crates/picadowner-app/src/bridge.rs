use gpui_kit::{App, Entity};
use picadowner_core::events::CoreEvent;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::state::AppState;

/// core 事件通过 mpsc 送到这里，再切回 GPUI 前台线程更新实体。
pub fn start(state: Entity<AppState>, mut receiver: UnboundedReceiver<CoreEvent>, cx: &mut App) {
    let weak = state.downgrade();
    cx.spawn(async move |cx| {
        while let Some(event) = receiver.recv().await {
            let _ = weak.update(cx, |this, cx| this.apply_event(event, cx));
        }
    })
    .detach();
}
