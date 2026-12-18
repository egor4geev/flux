use gpui::Context;

use crate::base::ui::components::Copied;

/// How long a Copy button says "Copied" ([`copy_button`](crate::base::ui::components::implementations::buttons::copy_button)).
pub const COPIED_FOR: std::time::Duration = std::time::Duration::from_millis(1500);

impl Copied {
    /// Copied now: the button says so for [`COPIED_FOR`], and the view is drawn again when it stops.
    pub fn now<V: 'static>(&mut self, cx: &mut Context<V>) {
        self.0 = Some(std::time::Instant::now());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }

    /// The button says "Copied".
    pub fn showing(&self) -> bool {
        self.0.is_some_and(|at| at.elapsed() < COPIED_FOR)
    }
}
