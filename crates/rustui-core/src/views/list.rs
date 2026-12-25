//! Lists in the inset grouped style of iOS 27.

use super::modifiers::Card;
use super::text::TextEl;
use super::*;
use crate::element::*;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::style::*;
use crate::view::{Dynamic, Never, View, primitive};

const INSET: f64 = 20.0;
const ROW_HEIGHT: f64 = 54.0;
const CORNER: f64 = 26.0;
const HEADER: f64 = 42.0 + 1.0 / 3.0;

/// Rows in rounded groups on a grey background, scrolling when needed.
pub struct List<C> {
    content: C,
}
#[allow(non_snake_case)]
pub fn List<C: View>(content: C) -> List<C> {
    List { content }
}
/// A [`List`] of settings; the two look the same.
#[allow(non_snake_case)]
pub fn Form<C: View>(content: C) -> List<C> {
    List { content }
}
primitive!([C: View] List<C>, |this, cx| {
    let list = ScrollView(ListContent(this.content)).background(Color::GROUPED_BACKGROUND);
    cx.with_env(|e| e.backdrop = Color::GROUPED_BACKGROUND, |cx| list.build(cx));
});

struct ListContent<C>(C);
primitive!([C: View] ListContent<C>, |this, cx| {
    let kids = cx.with_env(|e| (e.in_list, e.stack) = (true, None), |cx| cx.collect("list", |cx| this.0.build(cx)));
    // Loose rows between sections form sections of their own.
    let mut groups: Vec<Node> = Vec::new();
    let mut loose: Vec<Node> = Vec::new();
    for k in kids {
        if k.el.section().is_some() {
            flush(cx, &mut groups, &mut loose);
            groups.push(k);
        } else {
            loose.push(k);
        }
    }
    flush(cx, &mut groups, &mut loose);
    // A large title is margin enough above the first group.
    let large = cx.env.nav.as_ref().is_some_and(|n| !n.info.inline.get() && !n.info.title.borrow().is_empty());
    cx.push(ListEl { top: if large { 0.0 } else { 35.0 } }, groups);
});
fn flush(cx: &mut BuildCx, groups: &mut Vec<Node>, loose: &mut Vec<Node>) {
    if !loose.is_empty() {
        let id = cx.id.child(("loose", groups.len()));
        let node = cx.scope(("loose", groups.len()), |cx| section(cx, id, None, std::mem::take(loose), None));
        groups.push(node);
    }
}

struct ListEl {
    /// Space above the first group, unless it has a header.
    top: f64,
}
impl ListEl {
    /// Space between a group and the one before it.
    fn gap(&self, previous: Option<&Node>, next: &Node) -> f64 {
        let (header, _) = next.el.section().unwrap_or_default();
        let footer = previous.is_some_and(|p| p.el.section().is_some_and(|s| s.1));
        match previous {
            None => {
                if header {
                    0.0
                } else {
                    self.top
                }
            }
            Some(_) if footer && header => 0.0,
            Some(_) if header => 17.67,
            Some(_) => 35.0,
        }
    }
    fn tops(&self, n: &Node, q: Proposal, cx: &mut LayoutCx) -> (Vec<f64>, f64) {
        let mut y = 0.0;
        let mut tops = Vec::with_capacity(n.children.len());
        for (i, c) in n.children.iter().enumerate() {
            y += self.gap(i.checked_sub(1).map(|i| &n.children[i]), c);
            tops.push(y);
            y += c.measure(q, cx).height;
        }
        (tops, y)
    }
}
impl Element for ListEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(320.0);
        Size::new(width, self.tops(n, Proposal::new(width, None), cx).1 + 20.0)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let q = Proposal::new(size.width, None);
        let (tops, _) = self.tops(n, q, cx);
        n.children.iter_mut().zip(tops).for_each(|(c, y)| c.place(Point::new(0.0, y), q, cx));
    }
}

/// A group of rows with an optional header and footer.
pub struct Section<C> {
    header: Option<LocalizedStringResource>,
    footer: Option<LocalizedStringResource>,
    content: C,
}
/// Pass `()` for a section without a header.
#[allow(non_snake_case)]
pub fn Section<C: View>(header: impl IntoHeader, content: C) -> Section<C> {
    Section { header: header.into_header(), footer: None, content }
}
pub trait IntoHeader {
    fn into_header(self) -> Option<LocalizedStringResource>;
}
impl IntoHeader for () {
    fn into_header(self) -> Option<LocalizedStringResource> {
        None
    }
}
macro_rules! text_headers {
    ($($ty:ty),*) => {$(impl IntoHeader for $ty {
        fn into_header(self) -> Option<LocalizedStringResource> {
            Some(self.into())
        }
    })*};
}
text_headers!(&str, String, LocalizedStringResource);
impl<C> Section<C> {
    pub fn footer(mut self, text: impl Into<LocalizedStringResource>) -> Self {
        self.footer = Some(text.into());
        self
    }
}
impl<C> Dynamic for Section<C> {}
impl<C: View> View for Section<C> {
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        let rows = cx.collect("rows", |cx| self.content.build(cx));
        let id = cx.id;
        let node = section(cx, id, self.header, rows, self.footer);
        cx.out.push(node);
    }
}

fn section(cx: &mut BuildCx, id: Id, header: Option<LocalizedStringResource>, rows: Vec<Node>, footer: Option<LocalizedStringResource>) -> Node {
    let scheme = cx.env.scheme;
    let grey = Color::SECONDARY.resolve(scheme);
    let mut children = Vec::with_capacity(rows.len() + 2);
    let (has_header, has_footer) = (header.is_some(), footer.is_some());
    if let Some(h) = header {
        children.push(Node::new(id.child("header"), TextEl::plain(h.resolve(&cx.env.locale), Font::HEADLINE, grey), vec![]));
    }
    let count = rows.len();
    for (i, r) in rows.into_iter().enumerate() {
        let (first, last) = (i == 0, i + 1 == count);
        let (t, b) = (if first { CORNER } else { 0.0 }, if last { CORNER } else { 0.0 });
        // The row's identity follows its content, so rows animate as they move.
        let row_id = r.id.child("row");
        let row = Node::new(row_id, RowEl { separator: (!last).then(|| Color::SEPARATOR.resolve(scheme)) }, vec![r]);
        let card = Card { color: Color::SECONDARY_GROUPED_BACKGROUND.resolve(scheme), radii: [t, t, b, b] };
        children.push(Node::new(row_id.child("card"), card, vec![row]));
    }
    if let Some(f) = footer {
        let text = Text(f).font(Font::FOOTNOTE).foreground_style(Color::SECONDARY);
        children.append(&mut cx.collect("footer", |cx| text.build(cx)));
    }
    Node::new(id.child("section"), SectionEl { has_header, has_footer }, children)
}

struct SectionEl {
    has_header: bool,
    has_footer: bool,
}
impl SectionEl {
    fn frames(&self, n: &Node, width: f64, cx: &mut LayoutCx) -> (Vec<(Point, Proposal)>, f64) {
        let margin = super::navigation::page_margin(width);
        let inner = (width - 2.0 * margin).max(0.0);
        let text = Proposal::new((inner - 2.0 * INSET).max(0.0), None);
        let mut y = 0.0;
        let last = n.children.len().wrapping_sub(1);
        let mut out = Vec::with_capacity(n.children.len());
        for (i, c) in n.children.iter().enumerate() {
            if self.has_header && i == 0 {
                let height = c.measure(text, cx).height;
                out.push((Point::new(margin + INSET, (HEADER - height) / 2.0), text));
                y += HEADER;
            } else if self.has_footer && i == last {
                let height = c.measure(text, cx).height;
                out.push((Point::new(margin + INSET, y + 9.0), text));
                y += height + 15.0;
            } else {
                let p = Proposal::new(inner, None);
                out.push((Point::new(margin, y), p));
                y += c.measure(p, cx).height;
            }
        }
        (out, y)
    }
}
impl Element for SectionEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(320.0);
        Size::new(width, self.frames(n, width, cx).1)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let (frames, _) = self.frames(n, size.width, cx);
        for (c, (at, p)) in n.children.iter_mut().zip(frames) {
            c.place(at, p, cx);
        }
    }
    fn section(&self) -> Option<(bool, bool)> {
        Some((self.has_header, self.has_footer))
    }
}

struct RowEl {
    separator: Option<[f32; 4]>,
}
impl RowEl {
    fn proposal(p: Proposal) -> Proposal {
        Proposal::new(p.width.map(|w| (w - 2.0 * INSET).max(0.0)), None)
    }
}
impl Element for RowEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let s = n.children[0].measure(Self::proposal(p), cx);
        Size::new(p.width.unwrap_or(s.width + 2.0 * INSET), (s.height + 30.0).max(ROW_HEIGHT))
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let q = Self::proposal(p);
        let s = n.children[0].measure(q, cx);
        n.children[0].place(Point::new(INSET, (size.height - s.height) / 2.0), q, cx);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        n.paint_children(cx);
        if let Some(c) = self.separator {
            let h = cx.size.height;
            cx.fill_rect(Rect::new(INSET, h - 1.0, cx.size.width - INSET, h), c);
        }
    }
    fn forwards_hits(&self) -> bool {
        true
    }
}
