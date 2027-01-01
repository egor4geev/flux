use serde_json::{Map, Value, json};

use crate::model::drafts::{Draft, DraftBook, DraftKey};

/// How many drafts of a project are kept.
const MAX_DRAFTS: usize = 50;

impl DraftBook {
    /// `{"projects": {"/root": [{"chat": "<session>", "text": "…", "at": 1}, {"new": "…", …}]}}`;
    /// anything else in the file is skipped.
    pub(crate) fn parse(text: &str) -> Self {
        let value: Value = serde_json::from_str(text).unwrap_or_default();
        let read = |draft: &Value| {
            let id = |name: &str| {
                let id = draft[name].as_str().filter(|id| !id.is_empty());
                id.map(str::to_string)
            };
            let key = id("chat")
                .map(DraftKey::Chat)
                .or_else(|| id("new").map(DraftKey::New))?;
            let text = draft["text"].as_str().filter(|text| !is_blank(text))?;
            Some(Draft {
                key,
                text: text.to_string(),
                at: draft["at"].as_i64().unwrap_or_default(),
            })
        };
        let projects = value["projects"].as_object().into_iter().flatten();
        Self {
            projects: projects
                .map(|(root, drafts)| {
                    let drafts = drafts.as_array().into_iter().flatten();
                    (root.clone(), drafts.filter_map(read).collect::<Vec<_>>())
                })
                .filter(|(_, drafts)| !drafts.is_empty())
                .collect(),
        }
    }

    pub(crate) fn serialize(&self) -> String {
        let written = |draft: &Draft| {
            let (name, id) = match &draft.key {
                DraftKey::Chat(id) => ("chat", id),
                DraftKey::New(id) => ("new", id),
            };
            json!({ name: id, "text": draft.text, "at": draft.at })
        };
        let projects: Map<String, Value> = self
            .projects
            .iter()
            .map(|(root, drafts)| (root.clone(), drafts.iter().map(written).collect()))
            .collect();
        serde_json::to_string_pretty(&json!({ "projects": projects })).unwrap_or_default() + "\n"
    }

    /// The draft of a chat. The session's id is enough: a chat that went to a worktree is found.
    pub(crate) fn chat(&self, id: &str) -> Option<&Draft> {
        let mut drafts = self.projects.values().flatten();
        drafts.find(|draft| matches!(&draft.key, DraftKey::Chat(known) if known == id))
    }

    /// The latest draft a new chat of the project left, but for those that are `held`.
    pub(crate) fn left(&self, root: &str, held: impl Fn(&str) -> bool) -> Option<&Draft> {
        let drafts = self.projects.get(root).into_iter().flatten();
        drafts
            .filter(|draft| matches!(&draft.key, DraftKey::New(id) if !held(id)))
            .max_by_key(|draft| draft.at)
    }

    /// Keeps the draft in the project; one without words goes.
    pub(crate) fn keep(&mut self, root: &str, draft: Draft) {
        self.forget(&draft.key);
        if is_blank(&draft.text) {
            return;
        }
        let drafts = self.projects.entry(root.to_string()).or_default();
        drafts.push(draft);
        drafts.sort_by_key(|draft| draft.at);
        let extra = drafts.len().saturating_sub(MAX_DRAFTS);
        drafts.drain(..extra);
    }

    /// Puts `texts` in front of what is kept for the chat `id`.
    pub(crate) fn keep_before(&mut self, root: &str, id: &str, mut texts: Vec<String>, at: i64) {
        texts.extend(self.chat(id).map(|draft| draft.text.clone()));
        let draft = Draft {
            key: DraftKey::Chat(id.to_string()),
            text: texts.join("\n\n"),
            at,
        };
        self.keep(root, draft);
    }

    pub(crate) fn forget(&mut self, key: &DraftKey) {
        for drafts in self.projects.values_mut() {
            drafts.retain(|draft| &draft.key != key);
        }
        self.projects.retain(|_, drafts| !drafts.is_empty());
    }
}

fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(key: DraftKey, text: &str, at: i64) -> Draft {
        let text = text.to_string();
        Draft { key, text, at }
    }

    fn chat(id: &str) -> DraftKey {
        DraftKey::Chat(id.into())
    }

    fn new(id: &str) -> DraftKey {
        DraftKey::New(id.into())
    }

    #[test]
    fn a_draft_comes_back_until_it_is_sent() {
        let mut book = DraftBook::default();
        book.keep("/app", draft(chat("a"), "Fix the\nparser", 1));
        book.keep("/app", draft(chat("a"), "Fix the\nparser, please", 2));
        let read = DraftBook::parse(&book.serialize());
        assert_eq!(read, book);
        assert_eq!(read.chat("a").unwrap().text, "Fix the\nparser, please");
        assert_eq!(read.chat("b"), None);
        // Sent: the field is empty.
        book.keep("/app", draft(chat("a"), " \n", 3));
        assert_eq!(book, DraftBook::default());
    }

    #[test]
    fn returned_messages_go_in_front_of_the_draft() {
        let mut book = DraftBook::default();
        book.keep_before("/app", "a", vec!["first".into()], 1);
        book.keep_before("/app", "a", vec!["sent".into(), "after it".into()], 2);
        assert_eq!(book.chat("a").unwrap().text, "sent\n\nafter it\n\nfirst");
        book.keep_before("/app", "b", Vec::new(), 3);
        assert_eq!(book.chat("b"), None);
    }

    #[test]
    fn a_new_chat_takes_the_latest_one_left_in_its_project() {
        let mut book = DraftBook::default();
        book.keep("/app", draft(new("1"), "one", 1));
        book.keep("/app", draft(new("2"), "two", 2));
        book.keep("/app", draft(chat("c"), "a chat's", 9));
        book.keep("/other", draft(new("3"), "three", 3));
        let left = |held: &str| {
            let found = book.left("/app", |id| id == held);
            found.map(|draft| draft.text.as_str())
        };
        assert_eq!(left(""), Some("two"));
        assert_eq!(left("2"), Some("one"));
        assert_eq!(book.left("/none", |_| false), None);
    }

    #[test]
    fn a_broken_file_and_too_many_drafts_do_no_harm() {
        assert_eq!(DraftBook::parse("not json"), DraftBook::default());
        let text = r#"{"projects": {"/a": [{"chat": "", "text": "x"}, {"chat": "k"}, 5,
            {"new": "n", "text": "kept"}], "/b": "no"}}"#;
        let book = DraftBook::parse(text);
        assert_eq!(book.left("/a", |_| false).unwrap().text, "kept");
        assert_eq!(book.projects.len(), 1);
        let mut book = DraftBook::default();
        for at in 0..60 {
            book.keep("/a", draft(chat(&at.to_string()), "text", at));
        }
        assert_eq!(book.projects["/a"].len(), MAX_DRAFTS);
        assert_eq!(book.chat("9"), None);
        assert!(book.chat("59").is_some());
    }
}
