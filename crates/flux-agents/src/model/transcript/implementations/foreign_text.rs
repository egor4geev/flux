//! What the chat says of a text from outside that has closed it to running and debugging.

use crate::api::TaintSource;
use crate::model::cards::visible_line;
use flux_base::i18n::{tr, trf};

/// Whose text it is, for the user: "a web page", the plugin's name, "the server git".
fn source_label(source: &TaintSource) -> String {
    match source {
        TaintSource::Web => tr("a web page").to_string(),
        TaintSource::Page => tr("a page of the preview").to_string(),
        TaintSource::Plugin(name) => visible_line(name),
        TaintSource::Server(name) => trf("the server {0}", &[&visible_line(name)]),
        TaintSource::Agent(title) => trf("the agent “{0}”", &[&visible_line(title)]),
        TaintSource::Tool(name) => trf(
            "the tool {0} (Flux can't see whose text it brought)",
            &[&visible_line(name)],
        ),
        TaintSource::Unread => tr("earlier messages that couldn't be read").to_string(),
    }
}

/// Why the chat is closed, in a line.
pub(crate) fn why_blocked(source: &TaintSource) -> String {
    trf(
        "Source: {0}. Such text may ask the agent for what you didn't.",
        &[&source_label(source)],
    )
}
