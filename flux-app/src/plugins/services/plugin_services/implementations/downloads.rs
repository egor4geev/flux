use std::sync::Arc;

use gpui::Context;

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::{Notification, Progress};
use crate::i18n::trf;
use crate::plugins::PluginStore;
use crate::plugins::services::plugin_services::HelperDownloads;

// --- A helper's download in a window ---

/// `process.helper` has been downloading for over a second (`progress`: bytes so far, all bytes),
/// or has finished (none): a notification with the progress, gone when it ends.
pub(crate) fn helper_progress(
    store: &mut PluginStore,
    plugin: &Arc<str>,
    helper: &str,
    progress: Option<(u64, u64)>,
    cx: &mut Context<PluginStore>,
) {
    let key = (cx.entity_id(), plugin.clone(), helper.to_string());
    let Some(center) = store.notification_center() else {
        return;
    };
    let Some((done, total)) = progress else {
        if let Some(id) = cx.default_global::<HelperDownloads>().0.remove(&key) {
            center.update(cx, |center, cx| center.remove(id, cx));
        }
        return;
    };
    let fraction = (total > 0).then(|| (done as f32 / total as f32).clamp(0., 1.));
    let title = match fraction {
        Some(fraction) => {
            let percent = ((fraction * 100.).floor() as u32).to_string();
            trf("Downloading {0}… {1} %", &[&helper, &percent])
        }
        None => trf("Downloading {0}…", &[&helper]),
    };
    let progress = fraction.map_or(Progress::Indeterminate, Progress::Fraction);
    let known = cx.default_global::<HelperDownloads>().0.get(&key).copied();
    match known {
        Some(id) => center.update(cx, |center, cx| {
            center.update(id, |notification| notification.title = title.into(), cx);
            center.set_progress(id, Some(progress), cx);
        }),
        None => {
            let notification = Notification::info(title)
                .progress(progress)
                .group(NotificationGroup::Plugin(plugin.to_string().into()));
            let id = center.update(cx, |center, cx| center.notify(notification, cx));
            cx.default_global::<HelperDownloads>().0.insert(key, id);
        }
    }
}
