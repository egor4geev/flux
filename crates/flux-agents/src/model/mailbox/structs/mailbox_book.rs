use std::collections::HashMap;

use crate::model::mailbox::MailboxState;

/// Project-scoped registry of per-session mailboxes keyed by CLI session ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxBook {
    pub(in crate::model::mailbox) entries: HashMap<String, MailboxState>,
    pub(in crate::model::mailbox) default_max_auto_exchanges: u32,
}
