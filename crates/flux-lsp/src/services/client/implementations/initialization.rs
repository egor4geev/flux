use std::path::Path;

use serde_json::{Value, json};

pub(in crate::services::client) fn initialize_params(
    initialization_options: Option<&Value>,
    root: &Path,
    root_uri: &lsp_types::Uri,
    root_name: &str,
) -> Value {
    let mut params = json!({
        "processId": std::process::id(),
        "clientInfo": { "name": "Flux", "version": env!("CARGO_PKG_VERSION") },
        "rootPath": root.to_string_lossy(),
        "rootUri": root_uri,
        "workspaceFolders": [{ "uri": root_uri, "name": root_name }],
        "capabilities": client_capabilities(),
        "trace": "off",
    });
    if let Some(options) = initialization_options {
        params["initializationOptions"] = options.clone();
    }
    params
}

/// What flux-app can do with a server's answers. Positions are UTF-16 only; the window applies
/// workspace edits — ours and the server's own (`workspace/applyEdit`, after a code action's
/// command), with file operations; files a server registers to watch get their changes from the
/// window's watcher (part 10.5; relative patterns too); rust-analyzer tells whether it could load
/// the project (`experimental/serverStatus`).
fn client_capabilities() -> Value {
    json!({
        "experimental": {
            "serverStatusNotification": true,
        },
        "general": {
            "positionEncodings": ["utf-16"],
        },
        "workspace": {
            "applyEdit": true,
            "configuration": true,
            "workspaceFolders": true,
            // Pulled diagnostics are pulled again on `workspace/diagnostic/refresh`.
            "diagnostics": { "refreshSupport": true },
            "workspaceEdit": {
                "documentChanges": true,
                "resourceOperations": ["create", "rename", "delete"],
                "failureHandling": "abort",
            },
            "didChangeConfiguration": { "dynamicRegistration": false },
            "didChangeWatchedFiles": {
                "dynamicRegistration": true,
                "relativePatternSupport": true,
            },
            "executeCommand": { "dynamicRegistration": false },
            "symbol": {
                "dynamicRegistration": false,
                "symbolKind": { "valueSet": (1..=26).collect::<Vec<u32>>() },
            },
        },
        "textDocument": {
            "synchronization": {
                "dynamicRegistration": false,
                "willSave": false,
                "willSaveWaitUntil": false,
                "didSave": true,
            },
            "publishDiagnostics": {
                "relatedInformation": false,
                "versionSupport": true,
                "tagSupport": { "valueSet": [1, 2] },
                "codeDescriptionSupport": true,
                // Fixes ride in `data` (ruff): it goes back in a code action's context.
                "dataSupport": true,
            },
            // LSP 3.17: problems pulled after opening and editing (ESLint's server), with the
            // reports of related files.
            "diagnostic": {
                "dynamicRegistration": false,
                "relatedDocumentSupport": true,
            },
            "completion": {
                "dynamicRegistration": false,
                "contextSupport": true,
                "completionItem": {
                    "snippetSupport": true,
                    "commitCharactersSupport": false,
                    "documentationFormat": ["markdown", "plaintext"],
                    "deprecatedSupport": true,
                    "preselectSupport": true,
                    "tagSupport": { "valueSet": [1] },
                    // Enter inserts (up to the cursor), Tab replaces the whole word.
                    "insertReplaceSupport": true,
                    // Additional edits (imports) may come with the resolved item: flux-app applies
                    // them when it arrives. rust-analyzer offers auto-import items only then.
                    "resolveSupport": {
                        "properties": ["documentation", "detail", "additionalTextEdits"]
                    },
                    // Multi-line completions get the line's indentation (`adjustIndentation`).
                    "insertTextModeSupport": { "valueSet": [1, 2] },
                    "labelDetailsSupport": true,
                },
                "completionItemKind": { "valueSet": (1..=25).collect::<Vec<u32>>() },
            },
            "hover": {
                "dynamicRegistration": false,
                "contentFormat": ["markdown", "plaintext"],
            },
            "signatureHelp": {
                "dynamicRegistration": false,
                "signatureInformation": {
                    "documentationFormat": ["markdown", "plaintext"],
                    "parameterInformation": { "labelOffsetSupport": true },
                    "activeParameterSupport": true,
                },
            },
            "definition": { "dynamicRegistration": false, "linkSupport": true },
            "declaration": { "dynamicRegistration": false, "linkSupport": true },
            "typeDefinition": { "dynamicRegistration": false, "linkSupport": true },
            "implementation": { "dynamicRegistration": false, "linkSupport": true },
            "references": { "dynamicRegistration": false },
            "formatting": { "dynamicRegistration": false },
            "rangeFormatting": { "dynamicRegistration": false },
            "rename": {
                "dynamicRegistration": false,
                "prepareSupport": true,
                "prepareSupportDefaultBehavior": 1,
                "honorsChangeAnnotations": false,
            },
            // ⌥↵: quick fixes, refactorings, source actions; the edit may come with
            // `codeAction/resolve`.
            "codeAction": {
                "dynamicRegistration": false,
                "codeActionLiteralSupport": {
                    "codeActionKind": {
                        "valueSet": [
                            "", "quickfix", "refactor", "refactor.extract", "refactor.inline",
                            "refactor.rewrite", "source", "source.organizeImports",
                            "source.fixAll",
                        ],
                    },
                },
                "isPreferredSupport": true,
                "disabledSupport": true,
                "dataSupport": true,
                "resolveSupport": { "properties": ["edit"] },
                "honorsChangeAnnotations": false,
            },
        },
        "window": {
            "workDoneProgress": true,
            "showMessage": { "messageActionItem": { "additionalPropertiesSupport": false } },
            "showDocument": { "support": false },
        },
    })
}
