pub use phoenix_desktop::local_update::*;
use std::sync::Arc;

pub fn spawn(cx: &mut gpui::Context<crate::app::PhoenixApp>) {
    use futures::StreamExt;
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<()>();
    cx.spawn(async move |this, cx| {
        while rx.next().await.is_some() {
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        }
    })
    .detach();
    start(Arc::new(move || {
        let _ = tx.unbounded_send(());
    }));
}
