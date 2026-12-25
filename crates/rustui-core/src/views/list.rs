//! Lists in the inset grouped style of iOS 27.

use super::lazy::{Arrangement, Role, build_lazy};
use super::text::TextEl;
use super::*;
use crate::element::*;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::style::*;
use crate::view::{Dynamic, Never, View, component, primitive};
use std::cell::Cell;
use std::rc::Rc;

const INSET: f64 = 20.0;
const ROW_HEIGHT: f64 = 54.0;
const CORNER: f64 = 26.0;
const HEADER: f64 = 42.0 + 1.0 / 3.0;

/// Rows in rounded groups on a grey background, scrolling when needed.
#[derive(Clone)]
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

#[derive(Clone)]
struct ListContent<C>(C);
component!([C: View] ListContent<C>, |this, cx| {
    // A large title is margin enough above the first group.
    let large = cx.env.nav.as_ref().is_some_and(|n| !n.info.inline.get() && !n.info.title.borrow().is_empty());
    let style = ListStyle::new(cx.env.scheme, if large { 0.0 } else { 35.0 });
    build_lazy(cx, Axis::Vertical, Arrangement::List(Rc::new(style)), this.0);
});

/// How the rows of a list look and where they go.
pub(crate) struct ListStyle {
    /// Space above the first group, unless it has a header.
    top: f64,
    card: [f32; 4],
    separator: [f32; 4],
}
impl ListStyle {
    fn new(scheme: ColorScheme, top: f64) -> Self {
        ListStyle { top, card: Color::SECONDARY_GROUPED_BACKGROUND.resolve(scheme), separator: Color::SEPARATOR.resolve(scheme) }
    }
    /// The element around the content of a row.
    pub fn row(&self) -> impl Element + use<> {
        RowEl { card: self.card, separator: self.separator, ends: Cell::new((true, true)) }
    }
    /// Space above a group that comes after another one, or first.
    pub fn gap(&self, after_another: bool, after_footer: bool, has_header: bool) -> f64 {
        match (after_another, has_header) {
            (false, true) => 0.0,
            (false, false) => self.top,
            (true, true) if after_footer => 0.0,
            (true, true) => 17.67,
            (true, false) => 35.0,
        }
    }
    /// Places one node of a row that starts at `y`, and returns its height.
    pub fn place(&self, n: &mut Node, role: Role, ends: (bool, bool), y: f64, width: f64, cx: &mut LayoutCx) -> f64 {
        if n.el.section().is_some() {
            let p = Proposal::new(width, None);
            n.place(Point::new(0.0, y), p, cx);
            return n.frame.height();
        }
        let margin = super::navigation::page_margin(width);
        let inner = Proposal::new((width - 2.0 * margin).max(0.0), None);
        let text = Proposal::new((width - 2.0 * (margin + INSET)).max(0.0), None);
        match role {
            Role::Row => {
                n.el.set_row_ends(ends);
                n.place(Point::new(margin, y), inner, cx);
                n.frame.height()
            }
            Role::Header => {
                let height = n.measure(text, cx).height;
                n.place(Point::new(margin + INSET, y + (HEADER - height) / 2.0), text, cx);
                HEADER
            }
            Role::Footer => {
                n.place(Point::new(margin + INSET, y + 9.0), text, cx);
                n.frame.height() + 15.0
            }
        }
    }
}

/// A group of rows with an optional header and footer.
#[derive(Clone)]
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
        let style = ListStyle::new(cx.env.scheme, 0.0);
        let el = SectionEl { has_header: self.header.is_some(), has_footer: self.footer.is_some(), style };
        let mut children = cx.collect("header", |cx| self.header.map(Header).build(cx));
        let rows = cx.collect("rows", |cx| self.content.build(cx));
        // A row's identity follows its content, so rows animate as they move.
        children.extend(rows.into_iter().map(|r| Node::new(r.id.child("row"), el.style.row(), vec![r])));
        children.append(&mut cx.collect("footer", |cx| self.footer.map(footer).build(cx)));
        cx.push(el, children);
    }
    fn rows(self, to: &mut Rows) {
        if !to.in_list {
            return to.one(self);
        }
        to.start_group();
        if let Some(h) = self.header {
            to.scope("header", |to| to.with_role(Role::Header, |to| to.one(Header(h))));
        }
        to.scope("rows", |to| self.content.rows(to));
        if let Some(f) = self.footer {
            to.scope("footer", |to| to.with_role(Role::Footer, |to| to.one(footer(f))));
        }
        to.start_group();
    }
}

/// The title above a section.
#[derive(Clone)]
struct Header(LocalizedStringResource);
primitive!([] Header, |this, cx| {
    let text = this.0.resolve(&cx.env.locale);
    cx.push(TextEl::plain(text, Font::HEADLINE, Color::SECONDARY.resolve(cx.env.scheme)), vec![]);
});
fn footer(text: LocalizedStringResource) -> impl View {
    Text(text).font(Font::FOOTNOTE).foreground_style(Color::SECONDARY)
}

/// A section that is one row of a list, because it is inside another view.
struct SectionEl {
    has_header: bool,
    has_footer: bool,
    style: ListStyle,
}
impl SectionEl {
    fn role(&self, n: &Node, index: usize) -> Role {
        match index {
            0 if self.has_header => Role::Header,
            i if self.has_footer && i + 1 == n.children.len() => Role::Footer,
            _ => Role::Row,
        }
    }
}
impl Element for SectionEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(320.0);
        let margin = super::navigation::page_margin(width);
        let row = Proposal::new((width - 2.0 * margin).max(0.0), None);
        let text = Proposal::new((width - 2.0 * (margin + INSET)).max(0.0), None);
        let heights = n.children.iter().enumerate().map(|(i, c)| match self.role(n, i) {
            Role::Header => HEADER,
            Role::Footer => c.measure(text, cx).height + 15.0,
            Role::Row => c.measure(row, cx).height,
        });
        Size::new(width, heights.sum())
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let roles: Vec<Role> = (0..n.children.len()).map(|i| self.role(n, i)).collect();
        let mut y = 0.0;
        for (i, c) in n.children.iter_mut().enumerate() {
            let is_row = |i: Option<usize>| i.is_some_and(|i| roles.get(i) == Some(&Role::Row));
            y += self.style.place(c, roles[i], (!is_row(i.checked_sub(1)), !is_row(Some(i + 1))), y, size.width, cx);
        }
    }
    fn section(&self) -> Option<(bool, bool)> {
        Some((self.has_header, self.has_footer))
    }
}

/// A row on its part of the group's card.
struct RowEl {
    card: [f32; 4],
    separator: [f32; 4],
    /// Whether it is the first and the last of its group.
    ends: Cell<(bool, bool)>,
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
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.card.map(f64::from));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (first, last) = self.ends.get();
        let (t, b) = (if first { CORNER } else { 0.0 }, if last { CORNER } else { 0.0 });
        let color = [cx.data[0] as f32, cx.data[1] as f32, cx.data[2] as f32, cx.data[3] as f32];
        cx.fill(super::shapes::smooth_rect(cx.bounds(), [t, t, b, b]), super::shapes::solid(color));
        n.paint_children(cx);
        if !last {
            let h = cx.size.height;
            cx.fill_rect(Rect::new(INSET, h - 1.0, cx.size.width - INSET, h), self.separator);
        }
    }
    fn set_row_ends(&self, ends: (bool, bool)) {
        self.ends.set(ends);
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn forwards_hits(&self) -> bool {
        true
    }
}
