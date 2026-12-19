use std::rc::Rc;

use flux_plugin::api::ui::{PanelContent, PanelItem, PanelTab};
use gpui::{ListAlignment, ListState, px};

use crate::plugins::emoji;
use crate::plugins::ui::conversation::panel::{
    EmojiSection, Panel, Row, emoji_rows, plugin_rows, slot,
};

/// The list lays out this much above and below what is seen.
const OVERDRAW: f32 = 200.;

impl Panel {
    pub(in crate::plugins::ui::conversation) fn new() -> Self {
        Self {
            open: false,
            opened: 0,
            tab: PanelTab::Emoji,
            stickers: None,
            gifs: None,
            search: None,
            queries: Default::default(),
            emoji: Vec::new(),
            recent: Vec::new(),
            tone: 0,
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            current: 0,
            search_timer: None,
            visible_sent: None,
            visible_at: None,
            visible_timer: None,
            asked_more: [false; 3],
            button: Rc::default(),
            segments: Rc::default(),
            _search_events: None,
        }
    }

    pub(in crate::plugins::ui::conversation) fn is_open(&self) -> bool {
        self.open
    }

    /// What a tab shows (`panel` change): an answer to a search other than the tab's current
    /// one is dropped.
    pub(in crate::plugins::ui::conversation) fn set_content(&mut self, content: PanelContent) {
        let tab = content.tab;
        if tab == PanelTab::Emoji || content.query.trim() != self.queries[slot(tab)].trim() {
            return;
        }
        // A new search's answer starts at the top; the same search's (a page more, a fresher
        // one) keeps the place.
        let new_search = self
            .content(tab)
            .is_none_or(|before| before.query != content.query);
        self.asked_more[slot(tab)] = false;
        *self.content_mut(tab) = Some(content);
        if self.open && self.tab == tab {
            self.rebuild(new_search);
        }
    }

    /// Items replaced by their keys (`panel-put`), wherever they are in the tab.
    pub(in crate::plugins::ui::conversation) fn put(
        &mut self,
        tab: PanelTab,
        items: Vec<PanelItem>,
    ) {
        if tab == PanelTab::Emoji {
            return;
        }
        let Some(content) = self.content_mut(tab).as_mut() else {
            return;
        };
        for item in items {
            for section in &mut content.sections {
                for old in &mut section.items {
                    if old.key == item.key {
                        *old = item.clone();
                    }
                }
            }
        }
        // A GIF's size may have come with it: its rows follow.
        if self.open && self.tab == tab {
            self.rebuild(false);
        }
    }

    pub(in crate::plugins::ui::conversation::panel) fn content(
        &self,
        tab: PanelTab,
    ) -> Option<&PanelContent> {
        match tab {
            PanelTab::Emoji => None,
            PanelTab::Stickers => self.stickers.as_ref(),
            PanelTab::Gifs => self.gifs.as_ref(),
        }
    }

    /// A plugin tab's content (the emoji tab has none: its own is the GIFs' slot, never asked).
    pub(in crate::plugins::ui::conversation::panel) fn content_mut(
        &mut self,
        tab: PanelTab,
    ) -> &mut Option<PanelContent> {
        match tab {
            PanelTab::Stickers => &mut self.stickers,
            PanelTab::Emoji | PanelTab::Gifs => &mut self.gifs,
        }
    }

    /// The emoji tab's sections: the recent ones and the categories, or what the search found.
    fn emoji_sections(&self) -> Vec<EmojiSection> {
        let query = self.queries[slot(PanelTab::Emoji)].trim();
        if !query.is_empty() {
            return vec![EmojiSection {
                title: "",
                icon: None,
                items: emoji::search(query),
            }];
        }
        let recent = (!self.recent.is_empty()).then(|| EmojiSection {
            title: "Recent",
            icon: None,
            items: self.recent.clone(),
        });
        recent
            .into_iter()
            .chain(emoji::categories().iter().map(|category| EmojiSection {
                title: category.title,
                icon: Some(category.icon),
                items: category.emoji().iter().collect(),
            }))
            .collect()
    }

    /// The rows of the tab shown, again; `top` — the list starts over at the top, otherwise the
    /// rows that stayed keep their place.
    pub(in crate::plugins::ui::conversation::panel) fn rebuild(&mut self, top: bool) {
        let rows = match self.tab {
            PanelTab::Emoji => {
                self.emoji = self.emoji_sections();
                emoji_rows(&self.emoji)
            }
            tab => match self.content(tab) {
                None => vec![Row::Loading],
                Some(content) => plugin_rows(content, tab),
            },
        };
        let old = std::mem::replace(&mut self.rows, rows);
        if top {
            self.list.reset(self.rows.len());
            self.current = 0;
            self.visible_sent = None;
            return;
        }
        let same = old
            .iter()
            .zip(&self.rows)
            .take_while(|(old, new)| old == new)
            .count();
        if same < old.len() || same < self.rows.len() {
            self.list.splice(same..old.len(), self.rows.len() - same);
        }
    }

    /// The section a row belongs to.
    pub(in crate::plugins::ui::conversation::panel) fn section_of(&self, row: usize) -> usize {
        self.rows[..=row.min(self.rows.len().saturating_sub(1))]
            .iter()
            .rev()
            .find_map(|row| match row {
                Row::Heading(section) | Row::Items { section, .. } => Some(*section),
                _ => None,
            })
            .unwrap_or(0)
    }

    /// The row of a section's heading (or its first row).
    pub(in crate::plugins::ui::conversation::panel) fn row_of(
        &self,
        section: usize,
    ) -> Option<usize> {
        self.rows.iter().position(|row| match row {
            Row::Heading(at) | Row::Items { section: at, .. } => *at == section,
            _ => false,
        })
    }
}
