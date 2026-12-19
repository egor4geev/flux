//! Feedback (part 10.6), as JetBrains' Submit a Bug Report: Help → Report a Bug… opens the bug form
//! of Flux's repository on GitHub with this Flux and this Mac already filled in, Suggest a Feature…
//! and Ask a Question… open its Discussions; a plugin's Report an Issue goes where the plugin lives
//! (`flux-plugins` for the catalog's plugins, the plugin's own repository otherwise). About → Copy
//! takes the same facts ([`SystemInfo`]), as JetBrains' Copy and Close.
//!
//! The forms' fields are filled through the URL's query, by their ids ([`field`]): the forms in
//! `.github/` of both repositories use exactly these ids. GitHub documents this for issue forms
//! only: the Discussions' forms get the version (and macOS for a question) the same way, and may
//! leave them empty.

/// The structs, one per file.
mod structs {
    pub(super) mod mac_facts;
    pub(super) mod plugin_report;
    pub(super) mod system_info;
}
/// The code: the facts' text, a plugin's report, the GitHub forms and their links, this
/// computer's facts.
mod implementations {
    pub(super) mod issue_forms;
    mod plugin_report;
    pub(super) mod system_facts;
    mod system_info;
}

pub use implementations::issue_forms::AskQuestion;
pub use implementations::issue_forms::ReportBug;
pub use implementations::issue_forms::SuggestFeature;
#[cfg(doc)]
use implementations::issue_forms::field;
pub use implementations::issue_forms::init;
pub use implementations::issue_forms::report_bug;
pub use implementations::issue_forms::report_issue_link;
pub use implementations::system_facts::SYSTEM_NAME;
#[cfg(doc)]
use implementations::system_facts::build_version;
pub use implementations::system_facts::computer;
pub use implementations::system_facts::machine;
pub use implementations::system_facts::system_info;
pub use implementations::system_facts::system_info_with;
use structs::mac_facts::MacFacts;
pub use structs::plugin_report::PluginReport;
pub use structs::system_info::SystemInfo;
