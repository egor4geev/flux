//! Plugins built for the API 0.2 (`wit/v0.2`, part 10.3): Flux runs them with the code of the
//! current version.
//!
//! - The interfaces 0.3 left as they were (the same functions with the same types — wasmtime
//!   checks a function's type by its shape, not by the package it comes from) are answered by the
//!   current implementations under the 0.2 names; what 0.3 added to them (`dialogs.ask-form`,
//!   `git.new-branch`…) is there too, and a 0.2 plugin simply doesn't import it.
//! - The two interfaces whose types grew have 0.2 implementations that convert and go on to the
//!   current ones: `notifications` (an action's argument) and `ui` (a multi-line field, a badge).
//! - The exports are called through the 0.2 bindings: `run-command`'s context loses what 0.3
//!   added, and an event 0.2 doesn't know isn't delivered.
//!
//! Plugins built for 0.3 and 0.4 (`wit/v0.3`) are answered the same way by [`v03`], for 0.5
//! (`wit/v0.5`) by [`v05`].

/// Which API version a component was built for.
mod api_detection;
/// Plugins built for the API 0.10.
pub(crate) mod v010;
/// Plugins built for the API 0.11.
pub(crate) mod v011;
/// Plugins built for the API 0.2.
pub(crate) mod v02;
/// Plugins built for the API 0.3 and 0.4.
pub(crate) mod v03;
/// Plugins built for the API 0.5.
pub(crate) mod v05;
/// Plugins built for the API 0.6.
pub(crate) mod v06;
/// Plugins built for the API 0.7.
pub(crate) mod v07;
/// Plugins built for the API 0.8.
pub(crate) mod v08;
/// Plugins built for the API 0.9.
pub(crate) mod v09;

pub(crate) use api_detection::built_for;
pub(crate) use v02::{API, add_to_linker, bindings, command_context, event};
