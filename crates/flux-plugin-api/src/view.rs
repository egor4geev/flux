//! A tool window's content, built as a tree in Rust and flattened into the `ui::View` Flux draws:
//!
//! ```ignore
//! use flux_plugin_api::view::*;
//!
//! let mut tree = Tree::new().empty_text(tr("No TODO items"));
//! let file = tree.add(RowSpec::new("src/main.rs", "main.rs").icon("file:main.rs").badge("2"));
//! tree.add_child(file, RowSpec::new("src/main.rs:12", "TODO: handle errors").detail("12"));
//! let view = column("root", [
//!     toolbar("toolbar", [icon_button("refresh", "refresh", &tr("Refresh"))]),
//!     tree.into_element("items"),
//! ])
//! .into_view();
//! flux_plugin_api::host::ui::set_view("todo", &view);
//! ```
//!
//! ([`set_view`] does the last two steps at once.) Every element has an id: events name it, and
//! Flux keeps the element's state (a field's text, the scroll, expanded and selected rows) between
//! views by it. To start an element afresh — Expand All applying the rows' `expanded` again —
//! give it a new id.

mod parts;

pub use crate::host::ui::{AvatarSpec, ImageShape, ImageSpec, Look, ToggleStyle, Tone};
use crate::host::ui::{
    BadgeSpec, ButtonSpec, ConversationSpec, Element as RawElement, ElementKind, Property,
    RowAction, Span, Style, TextFieldSpec, ToggleSpec, TreeRow, TreeSpec, View,
};
pub use parts::*;

/// An element with its children, before flattening.
pub struct Element {
    id: String,
    kind: ElementKind,
    children: Vec<Element>,
    /// How it is drawn (API 0.12); its index is set when the tree is flattened.
    style: Style,
}

/// The style of an element that has none.
const PLAIN: Style = Style {
    element: 0,
    look: None,
    icon: None,
    width: None,
    keys: None,
};

impl Element {
    fn new(id: &str, kind: ElementKind) -> Self {
        Element {
            id: id.to_string(),
            kind,
            children: Vec::new(),
            style: PLAIN,
        }
    }

    /// An element of any kind, as the API has it: for what the builders here don't make.
    pub fn raw(id: &str, kind: ElementKind) -> Self {
        Self::new(id, kind)
    }

    fn with_children(mut self, children: impl IntoIterator<Item = Element>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    /// How the element is drawn (API 0.12): one of the parts Flux's own windows are made of. The
    /// functions [`pane`], [`page`], [`group`]… make an element with its look at once.
    pub fn look(mut self, look: Look) -> Self {
        self.style.look = Some(look);
        self
    }

    /// An icon before a text (in the text's tone), in a [`setting`], over a [`middle`] (API 0.12):
    /// a built-in name, `file:<name>`, or an SVG of the plugin. `warning` or `error` on a [`group`]
    /// makes it a notice.
    pub fn icon(mut self, icon: &str) -> Self {
        self.style.icon = Some(icon.to_string());
        self
    }

    /// The element's width in points (API 0.12): a [`pane`]'s, a [`page`]'s at most, a field's in a
    /// [`setting`], a board's column, the side of a [`qr`] code.
    pub fn width(mut self, width: u32) -> Self {
        self.style.width = Some(width);
        self
    }

    /// The view with this element as its root; its looks stay behind
    /// ([`Element::into_styled_view`]).
    pub fn into_view(self) -> View {
        self.into_styled_view().0
    }

    /// The view with this element as its root, and the looks of its elements (API 0.12).
    pub fn into_styled_view(self) -> (View, Vec<Style>) {
        let (mut elements, mut styles) = (Vec::new(), Vec::new());
        flatten(self, &mut elements, &mut styles);
        (View { elements }, styles)
    }
}

/// Shows `root` as the content of the tool window `window` (`[[tool-windows]]` of the manifest),
/// or of a tab `<window>/<key>` of a window with tabs.
pub fn set_view(window: &str, root: Element) {
    let (view, styles) = root.into_styled_view();
    if styles.is_empty() {
        crate::host::ui::set_view(window, &view);
    } else {
        crate::host::ui::set_styled_view(window, &view, &styles);
    }
}

/// Puts the keyboard in the text field `element` of the window's view (API 0.5): a search bar
/// opened by ⌘F (`UiEvent::Find`); Esc in it comes as `UiEvent::Cancelled`. The field may come
/// in the view set just before.
pub fn focus(window: &str, element: &str) {
    crate::host::ui::focus(window, element)
}

/// Opens the tab `key` of a window declared with `tabs = true` (API 0.5), titled `title`, or
/// brings it forward (retitled); `focus` — it takes the keyboard. Returns the tab's window name,
/// `<window>/<key>`, for [`set_view`], [`set_badge`], `ui::set_title`, `ui::hide` and the
/// conversation's updates; the events name the tab by it, and `Event::TabClosed` tells when it
/// is closed. Flux keeps the tab with the project: the plugin fills it again from its key when
/// it comes into sight (`Event::ToolWindowShown`).
pub fn open_tab(window: &str, key: &str, title: &str, focus: bool) -> String {
    crate::host::ui::open_tab(window, key, title, focus)
}

/// The window's mark (API 0.5): on the launchpad icon of a window of the left or the right
/// island, a count ("4"); on a tab, a dot after the title. `None` takes it away; it goes when the
/// plugin stops, too.
pub fn set_badge(window: &str, badge: Option<&str>) {
    crate::host::ui::set_badge(window, badge);
}

/// Appends the element and its subtree, and the looks they have; returns its index.
fn flatten(element: Element, out: &mut Vec<RawElement>, styles: &mut Vec<Style>) -> u32 {
    let index = out.len();
    if element.style != PLAIN {
        styles.push(Style {
            element: index as u32,
            ..element.style
        });
    }
    out.push(RawElement {
        id: element.id,
        kind: element.kind,
        children: Vec::new(),
    });
    let children: Vec<u32> = element
        .children
        .into_iter()
        .map(|child| flatten(child, out, styles))
        .collect();
    out[index].children = children;
    index as u32
}

/// Children top to bottom.
pub fn column(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    Element::new(id, ElementKind::Column).with_children(children)
}

/// Children left to right, centered vertically.
pub fn row(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    Element::new(id, ElementKind::Row).with_children(children)
}

/// The window's toolbar: buttons in a row under the title.
pub fn toolbar(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    Element::new(id, ElementKind::Toolbar).with_children(children)
}

/// Text of several spans.
pub fn text(id: &str, spans: impl IntoIterator<Item = Span>) -> Element {
    Element::new(id, ElementKind::Text(spans.into_iter().collect()))
}

/// Plain text.
pub fn label(id: &str, text: &str) -> Element {
    Element::new(id, ElementKind::Text(vec![span(text)]))
}

/// Markdown, drawn as Flux draws documentation: paragraphs, lists, code with highlighting, links.
pub fn markdown(id: &str, markdown: &str) -> Element {
    Element::new(id, ElementKind::Markdown(markdown.to_string()))
}

/// A text button; [`Button`] sets the rest.
pub fn button(id: &str, label: &str) -> Button {
    Button {
        id: id.to_string(),
        spec: ButtonSpec {
            label: Some(label.to_string()),
            icon: None,
            tooltip: None,
            primary: false,
            enabled: true,
            busy: false,
            badge: None,
        },
        style: PLAIN,
    }
}

/// An icon button with a tooltip: the toolbar's kind.
pub fn icon_button(id: &str, icon: &str, tooltip: &str) -> Element {
    Button {
        id: id.to_string(),
        spec: ButtonSpec {
            label: None,
            icon: Some(icon.to_string()),
            tooltip: Some(tooltip.to_string()),
            primary: false,
            enabled: true,
            busy: false,
            badge: None,
        },
        style: PLAIN,
    }
    .into()
}

/// A button being built; it becomes an [`Element`] with `.into()`. A press comes as `clicked`.
pub struct Button {
    id: String,
    spec: ButtonSpec,
    style: Style,
}

impl Button {
    /// An icon before the label: a built-in name, `file:<name>`, or an SVG of the plugin.
    pub fn icon(mut self, icon: &str) -> Self {
        self.spec.icon = Some(icon.to_string());
        self
    }

    /// Shown when the pointer rests on the button.
    pub fn tooltip(mut self, tooltip: &str) -> Self {
        self.spec.tooltip = Some(tooltip.to_string());
        self
    }

    /// The accent button: the main action, or the chosen one of a group.
    pub fn primary(mut self) -> Self {
        self.spec.primary = true;
        self
    }

    /// A disabled button is grayed out and doesn't press.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.spec.enabled = enabled;
        self
    }

    /// Work is in progress after its press (API 0.5): a spinner in place of the icon, and the
    /// button doesn't press — Next while the server answers.
    pub fn busy(mut self, busy: bool) -> Self {
        self.spec.busy = busy;
        self
    }

    /// A count after the label, in a small pill (API 0.5): an account's unread messages.
    pub fn badge(mut self, badge: &str) -> Self {
        self.spec.badge = Some(badge.to_string());
        self
    }

    /// How the button is drawn (API 0.12): `Look::Quiet`, `Look::Danger`, `Look::Link`,
    /// `Look::Menu`.
    pub fn look(mut self, look: Look) -> Self {
        self.style.look = Some(look);
        self
    }

    /// A shortcut that presses the button while the window has the keyboard (API 0.12): "cmd-n".
    pub fn keys(mut self, keys: &str) -> Self {
        self.style.keys = Some(keys.to_string());
        self
    }
}

impl From<Button> for Element {
    fn from(button: Button) -> Element {
        let mut element = Element::new(&button.id, ElementKind::Button(button.spec));
        element.style = button.style;
        element
    }
}

/// A text field; its changes come as `changed`, ↵ as `submitted`.
pub fn text_field(id: &str, text: &str, placeholder: Option<&str>) -> Element {
    Element::new(
        id,
        ElementKind::TextField(TextFieldSpec {
            text: text.to_string(),
            placeholder: placeholder.map(str::to_string),
            code: false,
            multiline: false,
            secret: false,
        }),
    )
}

/// A password field (API 0.5): the text shows as dots and isn't copied; changes come as
/// `changed`, ↵ as `submitted`.
pub fn password_field(id: &str, text: &str, placeholder: Option<&str>) -> Element {
    Element::new(
        id,
        ElementKind::TextField(TextFieldSpec {
            text: text.to_string(),
            placeholder: placeholder.map(str::to_string),
            code: false,
            multiline: false,
            secret: true,
        }),
    )
}

/// A field of several lines that grows with the text (API 0.3): ↵ — a new line, ⌘↵ — `submitted`;
/// changes come as `changed`. A comment, a description.
pub fn multiline_field(id: &str, text: &str, placeholder: Option<&str>) -> Element {
    Element::new(
        id,
        ElementKind::TextField(TextFieldSpec {
            text: text.to_string(),
            placeholder: placeholder.map(str::to_string),
            code: false,
            multiline: true,
            secret: false,
        }),
    )
}

/// A short colored label (API 0.3): a status, a priority, a count.
pub fn badge(id: &str, text: &str, tone: Tone) -> Element {
    Element::new(
        id,
        ElementKind::Badge(BadgeSpec {
            text: text.to_string(),
            tone,
            menu: false,
        }),
    )
}

/// A badge with ▾ whose click comes as `clicked` (API 0.3): a status that offers its transitions —
/// open a [`crate::picker::Picker::menu`] under it.
pub fn menu_badge(id: &str, text: &str, tone: Tone) -> Element {
    Element::new(
        id,
        ElementKind::Badge(BadgeSpec {
            text: text.to_string(),
            tone,
            menu: true,
        }),
    )
}

/// A switch with a label; a change comes as `toggled`.
pub fn switch(id: &str, label: &str, on: bool) -> Element {
    toggle(id, label, on, ToggleStyle::Switch)
}

/// A checkbox with a label; a change comes as `toggled`.
pub fn checkbox(id: &str, label: &str, on: bool) -> Element {
    toggle(id, label, on, ToggleStyle::Checkbox)
}

fn toggle(id: &str, label: &str, on: bool, style: ToggleStyle) -> Element {
    Element::new(
        id,
        ElementKind::Toggle(ToggleSpec {
            label: label.to_string(),
            on,
            style,
        }),
    )
}

/// A thin line between groups.
pub fn divider(id: &str) -> Element {
    Element::new(id, ElementKind::Divider)
}

/// Takes the free space of a row or a column: pushes what follows to the end.
pub fn spacer(id: &str) -> Element {
    Element::new(id, ElementKind::Spacer)
}

/// A progress bar: 0.0–1.0; none — indeterminate.
pub fn progress(id: &str, fraction: Option<f32>) -> Element {
    Element::new(id, ElementKind::Progress(fraction))
}

/// A span of plain text; the methods set its style.
pub fn span(text: &str) -> Span {
    Span {
        text: text.to_string(),
        tone: Tone::Normal,
        bold: false,
        code: false,
        highlight: false,
    }
}

/// Styles of a [`Span`]: `span("12").tone(Tone::Dim)`.
pub trait SpanStyle {
    /// The color's role: `Tone::Dim` for secondary text, `Tone::Error` for a failure.
    fn tone(self, tone: Tone) -> Self;
    /// Bold.
    fn bold(self) -> Self;
    /// In the code font.
    fn code(self) -> Self;
    /// Marked as a match.
    fn highlight(self) -> Self;
}

impl SpanStyle for Span {
    fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    fn code(mut self) -> Self {
        self.code = true;
        self
    }

    fn highlight(mut self) -> Self {
        self.highlight = true;
        self
    }
}

/// The rows of a tree or a list — or of cards, as a board's column (`Tree::cards`), or of two
/// lines, as a list of chats (`Tree::two_line`, API 0.5).
#[derive(Default)]
pub struct Tree {
    rows: Vec<TreeRow>,
    empty_text: Option<String>,
    cards: bool,
    two_line: bool,
}

impl Tree {
    /// No rows yet.
    pub fn new() -> Self {
        Tree::default()
    }

    /// The text in the middle when there are no rows.
    pub fn empty_text(mut self, text: &str) -> Self {
        self.empty_text = Some(text.to_string());
        self
    }

    /// The rows as cards (API 0.3), as on a board: the icon, the label and the badge on the first
    /// line, the subtitle under them (two lines at most), then the detail.
    pub fn cards(mut self) -> Self {
        self.cards = true;
        self
    }

    /// Rows of two lines (API 0.5), as a list of chats: the avatar or the icon on the left; the
    /// label and the detail on the first line, the subtitle and the badge on the second.
    pub fn two_line(mut self) -> Self {
        self.two_line = true;
        self
    }

    /// A top-level row; returns its index for [`Tree::add_child`].
    pub fn add(&mut self, row: RowSpec) -> u32 {
        self.push(None, row)
    }

    /// A child of the row at `parent`.
    pub fn add_child(&mut self, parent: u32, row: RowSpec) -> u32 {
        self.push(Some(parent), row)
    }

    fn push(&mut self, parent: Option<u32>, row: RowSpec) -> u32 {
        self.rows.push(TreeRow {
            key: row.key,
            parent,
            icon: row.icon,
            label: row.label,
            detail: row.detail,
            badge: row.badge,
            expanded: row.expanded,
            subtitle: row.subtitle,
            tags: row.tags,
            actions: row.actions,
            avatar: row.avatar,
            badge_tone: row.badge_tone,
            label_icons: row.label_icons,
            mention: row.mention,
        });
        (self.rows.len() - 1) as u32
    }

    /// No rows were added.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The tree as an element: it takes the remaining height and scrolls. A row's selection
    /// comes as `selected`, its opening (↵, a double click, a click on a row without children) as
    /// `activated`, its expansion as `expanded` — with the row's key.
    pub fn into_element(self, id: &str) -> Element {
        Element::new(
            id,
            ElementKind::Tree(TreeSpec {
                rows: self.rows,
                empty_text: self.empty_text,
                cards: self.cards,
                two_line: self.two_line,
            }),
        )
    }
}

/// A row: `RowSpec::new(key, label).icon("file:main.rs").detail("12")`.
pub struct RowSpec {
    key: String,
    label: Vec<Span>,
    icon: Option<String>,
    detail: Option<String>,
    badge: Option<String>,
    expanded: bool,
    subtitle: Option<Vec<Span>>,
    tags: Vec<BadgeSpec>,
    actions: Vec<RowAction>,
    avatar: Option<AvatarSpec>,
    badge_tone: Option<Tone>,
    label_icons: Vec<String>,
    mention: bool,
}

impl RowSpec {
    /// A row with a plain label; `key` is stable between views (events name the row by it).
    pub fn new(key: &str, label: &str) -> Self {
        Self::spans(key, vec![span(label)])
    }

    /// A row with a styled label.
    pub fn spans(key: &str, label: Vec<Span>) -> Self {
        RowSpec {
            key: key.to_string(),
            label,
            icon: None,
            detail: None,
            badge: None,
            expanded: false,
            subtitle: None,
            tags: Vec::new(),
            actions: Vec::new(),
            avatar: None,
            badge_tone: None,
            label_icons: Vec::new(),
            mention: false,
        }
    }

    /// A built-in icon, `file:<name>` for a file type, or an SVG of the plugin.
    pub fn icon(mut self, icon: &str) -> Self {
        self.icon = Some(icon.to_string());
        self
    }

    /// Dim text after the label: a path, a line number.
    pub fn detail(mut self, detail: &str) -> Self {
        self.detail = Some(detail.to_string());
        self
    }

    /// A count on the right.
    pub fn badge(mut self, badge: &str) -> Self {
        self.badge = Some(badge.to_string());
        self
    }

    /// The badge's color (API 0.5): `Tone::Accent` — unread, `Tone::Muted` — muted.
    pub fn badge_tone(mut self, tone: Tone) -> Self {
        self.badge_tone = Some(tone);
        self
    }

    /// A person's or a chat's picture in place of the icon (API 0.5).
    pub fn avatar(mut self, avatar: AvatarSpec) -> Self {
        self.avatar = Some(avatar);
        self
    }

    /// A small named icon right after the label (API 0.5): pinned, muted.
    pub fn label_icon(mut self, icon: &str) -> Self {
        self.label_icons.push(icon.to_string());
        self
    }

    /// An accent "@" before the badge (API 0.5): the user is mentioned in a message of the chat
    /// not read yet.
    pub fn mention(mut self) -> Self {
        self.mention = true;
        self
    }

    /// Expanded when first shown.
    pub fn expanded(mut self) -> Self {
        self.expanded = true;
        self
    }

    /// A second part of the row (API 0.3): after the label in a list, under it on a card — a
    /// task's title under its key.
    pub fn subtitle(mut self, subtitle: Vec<Span>) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// A small colored label (API 0.3): on a card, in a line under the subtitle; in a list, after
    /// the label — a tag, a deadline, story points.
    pub fn tag(mut self, text: &str, tone: Tone) -> Self {
        self.tags.push(BadgeSpec {
            text: text.to_string(),
            tone,
            menu: false,
        });
        self
    }

    /// A button of the row (API 0.3): on a card, at its foot; in a list, at the row's end while it
    /// is hovered or selected. A press comes as `row-action((row key, id))`.
    pub fn action(
        mut self,
        id: &str,
        label: Option<&str>,
        icon: Option<&str>,
        primary: bool,
    ) -> Self {
        self.actions.push(RowAction {
            id: id.to_string(),
            label: label.map(str::to_string),
            icon: icon.map(str::to_string),
            tooltip: None,
            primary,
        });
        self
    }

    /// The tooltip of the row's button `id` added by [`Self::action`]: an icon button's name
    /// ("Pin"), shown on hover. Nothing happens when the row has no such button.
    pub fn action_tooltip(mut self, id: &str, tooltip: &str) -> Self {
        if let Some(action) = self.actions.iter_mut().find(|action| action.id == id) {
            action.tooltip = Some(tooltip.to_string());
        }
        self
    }
}

/// A property of [`properties`] (API 0.3): a label and its value.
pub fn property(id: &str, label: &str, value: Vec<Span>) -> Property {
    Property {
        id: id.to_string(),
        label: label.to_string(),
        value,
        editable: false,
    }
}

/// An editable property: a ▾ after the value, a click comes as `activated(id)`; a picker opens
/// under it with the anchor `element((window, "<list>/<id>"))`.
pub fn editable_property(id: &str, label: &str, value: Vec<Span>) -> Property {
    Property {
        editable: true,
        ..property(id, label, value)
    }
}

/// Properties in two aligned columns (API 0.3): a task's fields.
pub fn properties(id: &str, properties: Vec<Property>) -> Element {
    Element::new(id, ElementKind::Properties(properties))
}

/// A picture (API 0.5), as wide as the column lets it, up to its own size; a click comes as
/// `UiEvent::Clicked`. Build the spec with [`crate::conversation::picture`].
pub fn image(id: &str, spec: ImageSpec) -> Element {
    Element::new(id, ElementKind::Image(spec))
}

/// A person's or a chat's picture (API 0.5), the size of a header's:
/// `avatar("chat-avatar", AvatarSpec::initials("АС", 6))`.
pub fn avatar(id: &str, spec: AvatarSpec) -> Element {
    Element::new(id, ElementKind::Avatar(spec))
}

/// A QR code of `text` (API 0.5): dark on light whatever the theme, for a phone's camera.
pub fn qr(id: &str, text: &str) -> Element {
    Element::new(id, ElementKind::Qr(text.to_string()))
}

/// A message feed with a field (API 0.5); it takes the remaining height. Its messages come by
/// [`crate::conversation::update`], not with the view: a new view keeps them by the id.
pub fn conversation(id: &str, spec: ConversationSpec) -> Element {
    Element::new(id, ElementKind::Conversation(spec))
}

/// A header (API 0.5): a picture, a title, a line under it; a click comes as `clicked` —
/// `header("chat-header", "Anna").avatar(…).subtitle([span("online").tone(Tone::Accent)])`.
pub fn header(id: &str, title: &str) -> Header {
    Header {
        id: id.to_string(),
        spec: crate::host::ui::HeaderSpec {
            avatar: None,
            title: title.to_string(),
            subtitle: Vec::new(),
            large: false,
        },
    }
}

/// A header being built; it becomes an [`Element`] with `.into()`.
pub struct Header {
    id: String,
    spec: crate::host::ui::HeaderSpec,
}

impl Header {
    pub fn avatar(mut self, avatar: AvatarSpec) -> Self {
        self.spec.avatar = Some(avatar);
        self
    }

    /// The line under the title.
    pub fn subtitle(mut self, spans: impl IntoIterator<Item = Span>) -> Self {
        self.spec.subtitle = spans.into_iter().collect();
        self
    }

    /// A profile's: a large picture over the centered title and line.
    pub fn large(mut self) -> Self {
        self.spec.large = true;
        self
    }
}

impl From<Header> for Element {
    fn from(header: Header) -> Element {
        Element::new(&header.id, ElementKind::Header(header.spec))
    }
}

/// Pictures in a grid of squares by groups (API 0.5): a chat's photos and videos by month. It
/// takes the remaining height; `more` — whether scrolling near the end asks for more
/// (`load-older`).
pub fn gallery(
    id: &str,
    items: Vec<crate::host::ui::GalleryItem>,
    more: crate::host::ui::History,
    empty_text: Option<&str>,
) -> Element {
    Element::new(
        id,
        ElementKind::Gallery(crate::host::ui::GallerySpec {
            items,
            more,
            empty_text: empty_text.map(str::to_string),
        }),
    )
}

/// A picture of a gallery, named by `key` in the events, under the heading `group`.
pub fn gallery_item(
    key: &str,
    image: ImageSpec,
    group: Option<&str>,
) -> crate::host::ui::GalleryItem {
    crate::host::ui::GalleryItem {
        key: key.to_string(),
        image,
        group: group.map(str::to_string),
        video: None,
    }
}

/// A video of a gallery (API 0.5, part 4): its poster in the square, its length in the corner; a
/// click opens it in Flux's media viewer.
pub fn gallery_video(
    key: &str,
    video: crate::host::ui::VideoSpec,
    group: Option<&str>,
) -> crate::host::ui::GalleryItem {
    crate::host::ui::GalleryItem {
        key: key.to_string(),
        image: video.poster.clone(),
        group: group.map(str::to_string),
        video: Some(video),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flattens_depth_first() {
        let view = column(
            "root",
            [
                toolbar("bar", [icon_button("refresh", "refresh", "Refresh")]),
                label("hint", "Nothing yet"),
            ],
        )
        .into_view();
        let ids: Vec<&str> = view.elements.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["root", "bar", "refresh", "hint"]);
        assert_eq!(view.elements[0].children, [1, 3]);
        assert_eq!(view.elements[1].children, [2]);
    }

    #[test]
    fn looks_name_their_elements_by_the_index_in_the_view() {
        let (view, styles) = row(
            "root",
            [
                pane(
                    "sections",
                    158,
                    [navigation("pages", [button("log", "Log").primary()])],
                ),
                page(
                    "page",
                    760,
                    [title("title", "Log"), label("plain", "Nothing")],
                ),
                button("new", "New").look(Look::Quiet).keys("cmd-n").into(),
            ],
        )
        .into_styled_view();
        let ids = |style: &Style| view.elements[style.element as usize].id.clone();
        let looks: Vec<(String, Option<Look>)> = styles
            .iter()
            .map(|style| (ids(style), style.look))
            .collect();
        assert_eq!(
            looks,
            [
                ("sections".to_string(), Some(Look::Pane)),
                ("pages".to_string(), Some(Look::Navigation)),
                ("page".to_string(), Some(Look::Page)),
                ("title".to_string(), Some(Look::Title)),
                ("new".to_string(), Some(Look::Quiet)),
            ]
        );
        assert_eq!(styles[0].width, Some(158));
        assert_eq!(styles[4].keys.as_deref(), Some("cmd-n"));
        let (_, none) = label("plain", "Nothing").into_styled_view();
        assert!(none.is_empty());
    }

    #[test]
    fn tree_rows_point_at_parents() {
        let mut tree = Tree::new();
        let file = tree.add(RowSpec::new("a", "a.rs").expanded());
        tree.add_child(file, RowSpec::new("a:1", "TODO"));
        let ElementKind::Tree(spec) = tree.into_element("items").kind else {
            panic!("not a tree");
        };
        assert_eq!(spec.rows[1].parent, Some(0));
        assert!(spec.rows[0].expanded);
    }

    #[test]
    fn a_row_actions_tooltip_names_its_button() {
        let mut tree = Tree::new();
        tree.add(
            RowSpec::new("chat", "Backend")
                .action("pin", None, Some("star"), false)
                .action("close", None, Some("close"), false)
                .action_tooltip("pin", "Pin")
                .action_tooltip("missing", "Nothing"),
        );
        let ElementKind::Tree(spec) = tree.into_element("chats").kind else {
            panic!("not a tree");
        };
        let tooltips: Vec<Option<&str>> = spec.rows[0]
            .actions
            .iter()
            .map(|action| action.tooltip.as_deref())
            .collect();
        assert_eq!(tooltips, [Some("Pin"), None]);
    }
}
