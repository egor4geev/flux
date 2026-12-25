//! The parameters of Settings → Updates.

use flux_update::Channel;
use gpui::App;

use crate::app::updates;
use crate::base::params::{Choice, Control, Param};
use crate::base::settings::{self, UpdateSettings};
use crate::i18n::tr;

/// The card on top: a place the search leads to.
pub(crate) const STATE: &str = "updates.state";

pub(crate) fn params(cx: &App) -> Vec<Param> {
    let current = settings::updates(cx);
    let default = UpdateSettings::default();
    let channels = vec![
        Choice::new(Channel::Stable.key(), tr("Stable"))
            .detail(tr("Released versions, tested in betas first")),
        Choice::new(Channel::Beta.key(), tr("Beta")).detail(tr(
            "Earlier builds of the next version: new features sooner, a few rough edges",
        )),
    ];
    vec![
        Param::switch(
            "updates.check_automatically",
            tr("Check for updates automatically"),
            current.check_automatically,
            default.check_automatically,
            |on, _, cx| settings::update_updates(cx, |updates| updates.check_automatically = on),
        )
        .heading(tr("Checking"))
        .hint(tr("A few seconds after Flux starts, then once a day."))
        .words(tr("ota new version")),
        Param::new(
            "updates.channel",
            tr("Channel"),
            Control::Radio(channels),
            current.channel.key(),
            default.channel.key(),
            |value, _, cx| {
                if let Some(channel) = value.as_str().and_then(Channel::from_key) {
                    choose_channel(channel, cx);
                }
            },
        )
        .heading(tr("Update Channel"))
        .words(tr("beta stable release channel")),
    ]
}

/// The new channel is asked at once.
fn choose_channel(channel: Channel, cx: &mut App) {
    if settings::updates(cx).channel == channel {
        return;
    }
    settings::update_updates(cx, |updates| updates.channel = channel);
    if let Some(updates) = updates::updates(cx) {
        updates.update(cx, |updates, cx| updates.channel_changed(cx));
    }
}
