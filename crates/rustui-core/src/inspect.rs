//! What an app is made of, in words, for `cargo rustui snapshot --views`. In
//! debug builds.

use crate::element::{Id, Node, Store};
use crate::geometry::{Affine, Point, Rect};
use crate::host::Host;
use std::fmt::{Debug, Write};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// A property of a view and how to show its value.
pub(crate) type Fact = (&'static str, Box<dyn Fn() -> String>);

static ON: AtomicBool = AtomicBool::new(false);
/// Has views remember what their state is called, from now on.
pub fn enable() {
    ON.store(true, Relaxed);
}
pub(crate) fn is_on() -> bool {
    ON.load(Relaxed)
}

/// Shows a value if its type can be printed. Rust picks the first of the traits
/// below that fits.
#[doc(hidden)]
pub struct Value<'a, T>(pub &'a T);
#[doc(hidden)]
pub trait Printable {
    fn text(&self) -> String;
}
impl<T: Debug> Printable for &Value<'_, T> {
    fn text(&self) -> String {
        let all = format!("{:?}", self.0);
        // One line of a list says enough.
        if all.chars().count() > 80 { all.chars().take(79).chain(['…']).collect() } else { all }
    }
}
#[doc(hidden)]
pub trait Unprintable {
    fn text(&self) -> String;
}
impl<T> Unprintable for Value<'_, T> {
    fn text(&self) -> String {
        "?".into()
    }
}

/// `notes::list::Row<..>` as `Row`.
fn short(name: &str) -> &str {
    let name = name.split('<').next().unwrap_or(name);
    name.rsplit("::").next().unwrap_or(name)
}

impl Host {
    /// The views on screen, a line for each, with its place in the window: those
    /// with a `body` or state of their own with that state and how often they
    /// ran, and what they are made of. Modifiers are left out.
    pub fn view_tree(&self) -> String {
        let mut lines = Lines { store: self.store(), open: Vec::new(), out: String::new() };
        if let Some(tree) = &self.tree {
            tree.children.iter().for_each(|n| lines.add(n, Affine::IDENTITY, Rect::ZERO, 0));
        }
        lines.out
    }
}

struct Lines<'a> {
    store: &'a Store,
    /// The components that `n` is in.
    open: Vec<Id>,
    out: String,
}
impl Lines<'_> {
    fn add(&mut self, n: &Node, outer: Affine, mut place: Rect, mut depth: usize) {
        let at = outer * Affine::translate(n.frame.origin().to_vec2());
        let own = at.transform_rect_bbox(Rect::from_origin_size(Point::ZERO, n.frame.size()));
        let where_it_is = format!("  {:.0},{:.0}  {:.0}×{:.0}", own.x0, own.y0, own.width(), own.height());
        let before = self.open.len();
        // The outermost comes last. The root is not a view of the app.
        for id in n.owners.iter().rev().filter(|id| **id != Id::ROOT) {
            let Some(c) = self.store.components.get(id).filter(|_| !self.open.contains(id)) else { continue };
            self.open.push(*id);
            let _ = write!(self.out, "{:1$}{2}{where_it_is}", "", depth * 2, short(c.name));
            for (name, value) in &c.facts {
                let _ = write!(self.out, "  {name}: {}", value());
            }
            let _ = writeln!(self.out, "  (ran {}{})", c.times, if c.times == 1 { " time" } else { " times" });
            (depth, place) = (depth + 1, own);
        }
        let says_more = n.children.is_empty() || own != place;
        if says_more && !n.el.is_modifier() {
            let name = short(n.el.name());
            let _ = writeln!(self.out, "{:1$}{2}{where_it_is}", "", depth * 2, name.strip_suffix("El").unwrap_or(name));
            (depth, place) = (depth + 1, own);
        }
        let mut data = Vec::new();
        n.el.animatable(&mut data);
        let inner = at * n.el.child_transform(n, n.frame.size(), &data);
        n.children.iter().for_each(|c| self.add(c, inner, place, depth));
        self.open.truncate(before);
    }
}
