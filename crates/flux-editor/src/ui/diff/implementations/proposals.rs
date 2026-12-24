//! An edit proposed by an agent or a plugin: the file on the left, the proposed text on the right, the
//! banner that takes the answer.

use std::path::PathBuf;

use flux_core::Document;
use gpui::prelude::*;
use gpui::{ClickEvent, Context, Entity, EventEmitter, Window, div, px};

use crate::Editor;
use crate::api::{AgentProposal, DiffViewEvent, PluginProposal, PluginProposalAnswer};
use crate::model::diff::{Base, normalize};
use crate::ui::diff::{AcceptProposal, DiffView, GitStore, Proposal, ProposalOwner};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

/// What Claude is told when the user rejects a proposal in its diff: the turn stops.
const REJECTED: &str =
    "The user rejected this edit. Stop and wait for the user to tell you how to proceed.";

impl EventEmitter<PluginProposalAnswer> for DiffView {}

impl DiffView {
    /// An edit an agent proposes (`request` of `session`): `original` — the file now (`None` — it
    /// doesn't exist yet), `proposed` — the text after the edit, on the right in an editor of its own.
    #[allow(clippy::too_many_arguments)]
    pub fn proposal(
        path: PathBuf,
        original: Option<String>,
        proposed: String,
        proposal: AgentProposal,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let AgentProposal {
            session,
            agent_id,
            request,
            reply,
            withdrawal,
        } = proposal;
        let descriptor = flux_base::agent_registry::descriptor(&agent_id, cx);
        let owner = ProposalOwner::Claude {
            session,
            request,
            reply,
            agent: descriptor
                .as_ref()
                .map_or_else(|| agent_id.clone(), |d| d.name.clone())
                .into(),
            glyph: descriptor.as_ref().map_or(IconName::Claude, |d| {
                flux_base::icons::agent_icon_name(&d.icon)
            }),
        };
        let mut view = Self::proposal_view(path, original, proposed, owner, git, window, cx);
        view._subscriptions.push(withdrawal);
        view
    }

    /// An edit a plugin proposes (part 8.2): `original` — the file now (the open document's text;
    /// `None` — it doesn't exist yet), `proposed` — the text after the edit, on the right in an
    /// editor of its own. The answer goes out as [`PluginProposalAnswer`].
    pub fn plugin_proposal(
        original: Option<String>,
        proposed: String,
        proposal: PluginProposal,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path = proposal.path.clone();
        let owner = ProposalOwner::Plugin(proposal);
        Self::proposal_view(path, original, proposed, owner, git, window, cx)
    }

    /// The view of a proposal: the file on the left, the proposed text on the right.
    fn proposal_view(
        path: PathBuf,
        original: Option<String>,
        proposed: String,
        owner: ProposalOwner,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let right = cx.new(|cx| {
            let mut editor = Editor::new(Document::from_text(&proposed), window, cx);
            editor.set_highlight_path(&path, cx);
            editor
        });
        let mut view = Self::build(path, git, Some(right), false, None, window, cx);
        view.proposal = Some(Proposal {
            owner,
            proposed,
            done: false,
            answered: false,
        });
        let base = match original.as_deref() {
            Some(text) if text.contains('\r') => normalize(text),
            Some(text) => text.to_string(),
            None => String::new(),
        };
        view.apply_base(Base::Text(base.into()), original.is_none(), window, cx);
        view
    }

    /// Whether this is a proposal (Claude's or a plugin's), not a diff of the file's changes: ⌘D
    /// opens its own tab.
    pub fn is_proposal(&self) -> bool {
        self.proposal.is_some()
    }

    /// Whether this is the proposal of the question `request` of `session`.
    pub fn is_proposal_of(&self, session: gpui::EntityId, request: &str) -> bool {
        self.proposal.as_ref().is_some_and(|proposal| {
            matches!(&proposal.owner, ProposalOwner::Claude { session: owner, request: asked, .. }
                if *owner == session && asked == request)
        })
    }

    /// The plugin's proposal this view shows, if it is one.
    pub fn proposed_by_plugin(&self) -> Option<&PluginProposal> {
        match &self.proposal.as_ref()?.owner {
            ProposalOwner::Plugin(proposal) => Some(proposal),
            ProposalOwner::Claude { .. } => None,
        }
    }

    /// The plugin's proposal, if it wasn't answered here: closing the tab answers it `closed`.
    pub fn unanswered_plugin_proposal(&self) -> Option<PluginProposal> {
        let proposal = self
            .proposal
            .as_ref()
            .filter(|proposal| !proposal.answered)?;
        match &proposal.owner {
            ProposalOwner::Plugin(proposal) => Some(proposal.clone()),
            ProposalOwner::Claude { .. } => None,
        }
    }

    /// The mark of a proposal's tab: Claude's, or the plugins' puzzle piece.
    pub fn proposal_icon(&self) -> Option<IconName> {
        Some(match self.proposal.as_ref()?.owner {
            ProposalOwner::Claude { glyph, .. } => glyph,
            ProposalOwner::Plugin(_) => IconName::Puzzle,
        })
    }

    /// The plugin withdrew its proposal: the tab closes (the plugin is answered `closed`).
    pub fn withdraw_proposal(&mut self, cx: &mut Context<Self>) {
        self.close_proposal(cx);
    }

    /// The plugin stopped: the tab closes, and nobody is told.
    pub fn drop_proposal(&mut self, cx: &mut Context<Self>) {
        if let Some(proposal) = &mut self.proposal {
            proposal.answered = true;
        }
        self.close_proposal(cx);
    }

    /// Accept: the right side — the proposal as it is, or as the user changed it — answers the
    /// question.
    pub(in crate::ui::diff) fn accept_proposal(&mut self, cx: &mut Context<Self>) {
        let (Some(proposal), Some(right)) = (&self.proposal, &self.working) else {
            return;
        };
        if proposal.done {
            return;
        }
        let text = right.read(cx).document.text().to_string();
        if let ProposalOwner::Plugin(plugin) = &proposal.owner {
            let plugin = plugin.clone();
            return self.answer_plugin(plugin, Some(text), cx);
        }
        let answer = if text == proposal.proposed {
            flux_agent::Answer::Allow {
                remember: Vec::new(),
            }
        } else {
            flux_agent::Answer::Edit {
                text,
                remember: Vec::new(),
            }
        };
        self.answer_proposal(answer, cx);
    }

    pub(in crate::ui::diff) fn reject_proposal(&mut self, cx: &mut Context<Self>) {
        if let Some(Proposal {
            owner: ProposalOwner::Plugin(plugin),
            ..
        }) = &self.proposal
        {
            let plugin = plugin.clone();
            return self.answer_plugin(plugin, None, cx);
        }
        self.answer_proposal(
            flux_agent::Answer::Deny {
                message: REJECTED.to_string(),
                interrupt: true,
            },
            cx,
        );
    }

    fn answer_proposal(&mut self, answer: flux_agent::Answer, cx: &mut Context<Self>) {
        let Some(proposal) = &self.proposal else {
            return;
        };
        if proposal.done {
            return;
        }
        let ProposalOwner::Claude { reply, request, .. } = &proposal.owner else {
            return;
        };
        reply(request, answer, cx);
        self.close_proposal(cx);
    }

    /// A plugin's proposal is answered: the answer goes out, the tab closes.
    fn answer_plugin(
        &mut self,
        plugin: PluginProposal,
        accepted: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(proposal) = &mut self.proposal else {
            return;
        };
        if proposal.done {
            return;
        }
        proposal.answered = true;
        cx.emit(PluginProposalAnswer {
            proposal: plugin,
            accepted,
        });
        self.close_proposal(cx);
    }

    /// The question is over: the tab closes (once).
    fn close_proposal(&mut self, cx: &mut Context<Self>) {
        if let Some(proposal) = &mut self.proposal
            && !proposal.done
        {
            proposal.done = true;
            cx.emit(DiffViewEvent::Close);
        }
    }

    /// The banner of a proposal: who proposes what, Reject, Accept (⌘↵).
    pub(in crate::ui::diff) fn render_proposal_banner(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let proposal = self.proposal.as_ref()?;
        let ui = Theme::ui(cx);
        let name = self.file_name();
        let changed = self
            .working
            .as_ref()
            .is_some_and(|right| *right.read(cx).document.text() != proposal.proposed);
        let accept_keys = self.shortcut(&AcceptProposal, window, cx);
        let (glyph, headline) = match &proposal.owner {
            ProposalOwner::Claude { agent, glyph, .. } => {
                (*glyph, trf("{0} proposes changes to {1}", &[agent, &name]))
            }
            ProposalOwner::Plugin(plugin) => (
                IconName::Puzzle,
                trf("{0} proposes changes to {1}", &[&plugin.name, &name]),
            ),
        };
        Some(
            div()
                .flex_none()
                .mx(px(ui::GAP))
                .mt(px(ui::GAP))
                .px(px(10.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(px(ui::RADIUS_MD))
                .bg(UiColors::tint(ui.accent, 0.12))
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.35))
                .child(icon(glyph, ui.accent_text).size(px(15.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(headline),
                        )
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .child(if changed {
                                    tr("Accept applies your version of the right side")
                                } else {
                                    tr("Edit the right side or reject changes one by one")
                                }),
                        ),
                )
                .child(
                    ui::text_button("proposal-reject", tr("Reject"), true, ui).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.reject_proposal(cx)),
                    ),
                )
                .child(
                    ui::primary_button("proposal-accept", tr("Accept"), true, ui)
                        .when_some(accept_keys, |button, keys| {
                            button.tooltip(ui::tooltip(tr("Accept"), Some(keys)))
                        })
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.accept_proposal(cx)),
                        ),
                ),
        )
    }
}
