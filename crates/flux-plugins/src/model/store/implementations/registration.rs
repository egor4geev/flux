use gpui::{App, actions};

actions!(
    plugins,
    [
        /// Settings → Plugins.
        OpenManager,
        /// Install Plugin from Disk…: a folder (under development) or an archive.
        InstallFromDisk,
        /// Rebuilds and reloads the plugins under development.
        ReloadDevPlugins,
    ]
);

pub fn init(host: crate::PluginHost, cx: &mut App) {
    cx.set_global(host);
}
