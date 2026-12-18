//! Renaming a symbol.

use std::path::{Path, PathBuf};

use flux_lsp::lsp_types::request::PrepareRenameRequest;
use flux_lsp::lsp_types::{OneOf, PrepareRenameResponse, RenameOptions};
use gpui::{Context, Window};

use crate::editor::model::navigation::{RenameSymbol, Request, report};
use crate::editor::rename;
use crate::i18n::tr;
use crate::workspace::Workspace;

// --- Rename ---

pub(in crate::editor::model::navigation) fn rename_symbol(
    workspace: &mut Workspace,
    _: &RenameSymbol,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(request) = Request::active(workspace, cx) else {
        return;
    };
    let prepare = request.server.capabilities().is_some_and(|capabilities| {
        matches!(
            capabilities.rename_provider,
            Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
                ..
            }))
        )
    });
    if !prepare {
        return rename::open(workspace, request, None, None, window, cx);
    }
    // The server says what can be renamed and where its name is.
    let response = request
        .server
        .request::<PrepareRenameRequest>(request.position_params());
    let task = cx.spawn_in(window, async move |this, cx| {
        let result = response.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(Some(PrepareRenameResponse::Range(range))) => {
                rename::open(this, request, Some(range), None, window, cx)
            }
            Ok(Some(PrepareRenameResponse::RangeWithPlaceholder { range, placeholder })) => {
                rename::open(this, request, Some(range), Some(placeholder), window, cx)
            }
            Ok(Some(PrepareRenameResponse::DefaultBehavior { .. })) => {
                rename::open(this, request, None, None, window, cx)
            }
            Ok(None) => this.show_message(tr("This symbol can't be renamed").into(), cx),
            Err(error) => report(this, "Can't rename: {0}", &error, &request.server, cx),
        })
        .ok();
    });
    workspace.navigation.pending = Some(task);
}

/// Path for comparing files: canonical, or as is if it can't be resolved.
pub(crate) fn canonical(path: &Path) -> PathBuf {
    flux_platform::path_style::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
