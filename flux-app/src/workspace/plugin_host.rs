//! Bind plugin requests to the owning window and automation service.
use super::Workspace;
use crate::plugins::PluginHost;
use gpui::App;

pub(crate) fn init_plugin_host(cx: &mut App) {
    crate::plugins::init(
        PluginHost {
            store: |window, cx| {
                Some(
                    window
                        .downcast::<Workspace>()?
                        .read(cx)
                        .ok()?
                        .plugins
                        .clone(),
                )
            },
            project_window: super::plugin_tasks::project_window,
            service_started: crate::flows::service::service_started,
            automation: crate::flows::service::handle_plugin_call,
            report: crate::app::feedback::report_plugin_issue,
            toggle_input: |build, window, cx| {
                if let Some(root) = window.root::<Workspace>().flatten() {
                    root.update(cx, |workspace, cx| {
                        workspace.open_plugin_dialog(window, cx, build)
                    });
                }
            },
            reveal: |id, window, cx| {
                if let Some(root) = window.root::<Workspace>().flatten() {
                    root.update(cx, |workspace, cx| {
                        crate::frame::settings_view::open_plugin(workspace, id, window, cx)
                    });
                }
            },
        },
        cx,
    );
}
