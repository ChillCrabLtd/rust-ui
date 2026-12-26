//! Which parts of the view tree run again, and how the result is put back.
//!
//! A component is a view that can run on its own: one with a `body`, or a
//! built-in view with state. The store keeps a copy of each, what it read, and
//! what it owns. When something it read changes, only its nodes are replaced.
//! When its parent runs again and gives it the same values, it is skipped: it
//! leaves placeholders, which its existing nodes are then moved into.

use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::state::{self, Mark, Readers, Scope, SlotId};
use std::any::{Any, TypeId};
use std::rc::Rc;

/// A view that is kept to be built again.
trait Prototype: Any {
    #[cfg(debug_assertions)]
    fn name(&self) -> &'static str;
    fn build(&self, cx: &mut BuildCx);
}
struct Kept<V> {
    view: V,
    build: fn(V, &mut BuildCx),
}
impl<V: Clone + 'static> Prototype for Kept<V> {
    #[cfg(debug_assertions)]
    fn name(&self) -> &'static str {
        crate::hot::name_of::<V>()
    }
    fn build(&self, cx: &mut BuildCx) {
        (self.build)(self.view.clone(), cx);
    }
}

/// Something a view tells a container above it, such as the title of a page.
/// Containers collect these while they are built.
pub(crate) type Message = Rc<dyn Fn(&mut Store)>;

/// Enough about a node for its parent to be built without it.
#[derive(Clone)]
struct Outline {
    id: Id,
    el: Rc<dyn Element>,
}
impl Outline {
    fn of(n: &Node) -> Self {
        Outline { id: n.id, el: n.el.clone() }
    }
    fn placeholder(&self, component: Id, index: usize) -> Node {
        let mut n = Node::shared(self.id, self.el.clone(), vec![]);
        n.owners.push(component);
        n.placeholder = Some((component, index));
        n
    }
}

pub(crate) struct Component {
    /// Of its type.
    #[cfg(debug_assertions)]
    pub(crate) name: &'static str,
    /// How often it has run, and what there is to say about it.
    #[cfg(debug_assertions)]
    pub(crate) times: u32,
    #[cfg(debug_assertions)]
    pub(crate) facts: Vec<crate::inspect::Fact>,
    parent: Id,
    view: Rc<dyn Prototype>,
    env: Rc<Env>,
    /// Each run of any component has a number of its own.
    run: u64,
    /// The run of the parent that contained this one last.
    seen: u64,
    reads: Vec<Rc<Readers>>,
    entries: Vec<Id>,
    pub(crate) children: Vec<Id>,
    output: Vec<Outline>,
    messages: Vec<(Id, Message)>,
    /// Whether this or a component inside has messages.
    speaks: bool,
    /// State of rows that scrolled out of sight, by row and identity.
    asleep: IdMap<Vec<(Id, Vec<SlotId>)>>,
}

/// Nodes that a build left out of the tree.
pub(crate) struct Removed {
    pub nodes: Vec<Node>,
    /// The node they were children of.
    pub from: Id,
    /// The placement of that node's space in the window, and whether children
    /// fade out there. Otherwise it is known after layout.
    pub at: Option<(Affine, bool)>,
}

impl BuildCx<'_> {
    /// Builds `view` as a component, or skips it if `same` finds nothing new.
    pub(crate) fn component<V: Clone + 'static>(&mut self, view: V, same: fn(&V, &V) -> bool, build: fn(V, &mut BuildCx)) {
        let mut natural = self.id.child(TypeId::of::<V>());
        let mut id = self.identity::<V>(natural);
        // Views that share an identity, as with repeated keys, go by their order.
        while self.store.components.get(&id).is_some_and(|c| c.seen == self.run) {
            natural = natural.child("again");
            id = self.identity::<V>(natural);
        }
        self.children.push(id);
        let clean = !self.store.everything && self.store.scope(id).needs() != Some(Mark::Build);
        // Old and new versions of a view are equal, but do not do the same.
        #[cfg(debug_assertions)]
        let clean = clean && !self.store.moved.code_is_new;
        if let Some(c) = self.store.components.get_mut(&id).filter(|_| clean)
            && (Rc::ptr_eq(&c.env, &self.env) || c.env == self.env)
            && (&*c.view as &dyn Any).downcast_ref::<Kept<V>>().is_some_and(|old| same(&old.view, &view))
        {
            c.seen = self.run;
            self.out.extend(c.output.iter().enumerate().map(|(i, o)| o.placeholder(id, i)));
            return self.store.repeat_messages(id);
        }
        let nodes = self.store.run(id, self.owner, self.run, Rc::new(Kept { view, build }), self.env.clone());
        self.out.extend(nodes);
    }

    /// The identity of the component that would have this one if the app's code
    /// had always been the same.
    #[cfg(debug_assertions)]
    fn identity<V>(&mut self, natural: Id) -> Id {
        self.store.identity_of(natural, self.run, crate::hot::name_of::<V>())
    }
    #[cfg(not(debug_assertions))]
    fn identity<V>(&mut self, natural: Id) -> Id {
        natural
    }

    /// Has a container above collect something. When the view runs again without
    /// that container, the container runs too, unless `key` shows that the
    /// message is the same as last time.
    pub(crate) fn tell(&mut self, key: Option<u64>, message: impl Fn(&mut Store) + 'static) {
        self.tell_container(Env::same_containers, key, message);
    }
    /// The same for the tab view around it, however many pages are in between.
    pub(crate) fn tell_tabs(&mut self, key: Option<u64>, message: impl Fn(&mut Store) + 'static) {
        self.tell_container(Env::same_tabs, key, message);
    }
    /// The same for the chart that a mark is in.
    pub(crate) fn tell_chart(&mut self, message: impl Fn(&mut Store) + 'static) {
        self.tell_container(Env::same_chart, None, message);
    }
    /// The same for the row of a list that this view is in.
    pub(crate) fn tell_row(&mut self, message: impl Fn(&mut Store) + 'static) {
        self.tell_container(Env::same_row, None, message);
    }
    fn tell_container(&mut self, same: fn(&Env, &Env) -> bool, key: Option<u64>, message: impl Fn(&mut Store) + 'static) {
        let mut container = self.owner;
        // The outermost component that sees the container is inside it.
        while let Some(c) = self.store.components.get(&container)
            && c.parent != container
            && same(&c.env, &self.env)
        {
            container = c.parent;
        }
        let (message, scope): (Message, Scope) = (Rc::new(message), self.store.scope(container));
        let entry = self.entry();
        let news = key.is_none() || entry.said != key;
        (entry.said, entry.told) = (key, Some(container));
        if self.store.running.contains(&container) {
            message(self.store);
        } else if news {
            scope.mark(Mark::Build);
        }
        self.messages.push((container, message));
    }

    /// Keeps a component that is only built during layout.
    pub(crate) fn keep(&mut self, id: Id) {
        self.children.push(id);
        if let Some(c) = self.store.components.get_mut(&id) {
            c.seen = self.run;
        }
    }
}

/// A component that is built during layout, for containers whose content
/// depends on their size. [`BuildCx::keep`] keeps it for `parent`.
pub(crate) struct Late {
    pub id: Id,
    pub parent: Id,
    pub env: Rc<Env>,
    /// The nodes it had, and the node they are the children of.
    pub old: Vec<Node>,
    pub from: Id,
}
impl LayoutCx<'_> {
    pub(crate) fn build<V: Clone + 'static>(&mut self, late: Late, view: V, build: fn(V, &mut BuildCx)) -> Vec<Node> {
        let store = &mut *self.store;
        let seen = store.components.get(&late.parent).map_or(0, |c| c.run);
        let asleep = store.components.get_mut(&late.parent).and_then(|c| c.asleep.remove(&late.id)).unwrap_or_default();
        let woken: Vec<Id> = asleep.iter().map(|(id, _)| *id).collect();
        store.entries.extend(asleep.into_iter().map(|(id, states)| (id, Entry { states, ..Entry::default() })));
        let mut new = store.run(late.id, late.parent, seen, Rc::new(Kept { view, build }), late.env);
        for id in woken {
            // Nothing asked for it, as the row looks different now.
            if store.entries.get(&id).is_some_and(|e| e.run == 0) {
                store.released.extend(store.entries.remove(&id).into_iter().flat_map(|e| e.states));
            }
        }
        let rest = store.settle(&mut new, late.old);
        store.removed.push(Removed { nodes: rest, from: late.from, at: None });
        new
    }

    /// Drops the components in `parent` that are not among `rows`, along with
    /// `nodes`. Those still in `content` keep their state for when they return;
    /// `None` means that all are. The others were removed, and may fade out.
    pub(crate) fn leave(&mut self, parent: Id, from: Id, nodes: IdMap<Vec<Node>>, rows: &[Id], content: impl Fn() -> Option<IdSet>) {
        let store = &mut *self.store;
        if !nodes.is_empty()
            && let Some(content) = content()
        {
            let gone = nodes.into_iter().filter(|(id, _)| !content.contains(id));
            store.removed.extend(gone.map(|(_, nodes)| Removed { nodes, from, at: None }));
        }
        let Some(c) = store.components.get_mut(&parent) else { return };
        let before = std::mem::replace(&mut c.children, rows.to_vec());
        let mut asleep = std::mem::take(&mut c.asleep);
        let rows: IdSet = rows.iter().copied().collect();
        for id in before.into_iter().filter(|id| !rows.contains(id)) {
            let mut states = Vec::new();
            store.take_states(id, &mut states);
            store.remove(id);
            if !states.is_empty() {
                asleep.insert(id, states);
            }
        }
        if !asleep.is_empty()
            && let Some(content) = content()
        {
            let gone = asleep.extract_if(|id, _| !content.contains(id));
            store.released.extend(gone.flat_map(|(_, states)| states).flat_map(|(_, states)| states));
        }
        if let Some(c) = store.components.get_mut(&parent) {
            c.asleep = asleep;
        }
    }
}

impl Store {
    pub fn scope(&self, id: Id) -> Scope {
        Scope { host: self.host, id }
    }

    /// Builds the root component for the first time.
    pub fn build_root<V: Clone + 'static>(&mut self, view: V, build: fn(V, &mut BuildCx), env: Rc<Env>) -> Vec<Node> {
        self.run(Id::ROOT, Id::ROOT, 0, Rc::new(Kept { view, build }), env)
    }
    /// Has the root component show something else from now on.
    #[cfg(debug_assertions)]
    pub fn set_root<V: Clone + 'static>(&mut self, view: V, build: fn(V, &mut BuildCx)) {
        if let Some(c) = self.components.get_mut(&Id::ROOT) {
            c.view = Rc::new(Kept { view, build });
        }
    }
    pub fn set_root_env(&mut self, env: Rc<Env>) {
        if let Some(c) = self.components.get_mut(&Id::ROOT) {
            c.env = env;
            self.scope(Id::ROOT).mark(Mark::Build);
        }
    }

    pub fn is_root_env(&self, env: &Env) -> bool {
        self.components.get(&Id::ROOT).is_some_and(|c| *c.env == *env)
    }

    /// Repeats what a skipped component and those inside it told containers
    /// that are being built.
    fn repeat_messages(&mut self, id: Id) {
        let Some(c) = self.components.get(&id).filter(|c| c.speaks) else { return };
        let (messages, children) = (c.messages.clone(), c.children.clone());
        for (container, message) in messages {
            if self.running.contains(&container) {
                message(self);
            }
        }
        children.into_iter().for_each(|c| self.repeat_messages(c));
    }

    /// Builds a component, and drops what it no longer contains. The nodes may
    /// have placeholders, which [`Store::settle`] fills.
    fn run(&mut self, id: Id, parent: Id, seen: u64, view: Rc<dyn Prototype>, env: Rc<Env>) -> Vec<Node> {
        let scope = self.scope(id);
        scope.clear();
        self.runs += 1;
        let run = self.runs;
        let (reads, entries, children) = (Vec::new(), Vec::new(), Vec::new());
        let new = Component {
            #[cfg(debug_assertions)]
            name: view.name(),
            #[cfg(debug_assertions)]
            times: self.components.get(&id).map_or(0, |c| c.times) + 1,
            #[cfg(debug_assertions)]
            facts: Vec::new(),
            parent,
            view: view.clone(),
            env: env.clone(),
            run,
            seen,
            reads,
            entries,
            children,
            output: vec![],
            messages: vec![],
            speaks: false,
            asleep: IdMap::default(),
        };
        let mut old = self.components.insert(id, new);
        #[cfg(debug_assertions)]
        if let Some(c) = &old {
            self.compare_with(c, run);
        }
        if let Some(c) = &mut old {
            c.reads.iter().for_each(|r| r.forget(scope));
            let asleep = std::mem::take(&mut c.asleep);
            self.components.entry(id).and_modify(|new| new.asleep = asleep);
        }
        // What it presents takes the place of what it presented before.
        let at = self.presented.iter().position(|o| o.owners.last() == Some(&id)).unwrap_or(self.presented.len());
        let stale = self.presented.extract_if(.., |o| o.owners.last() == Some(&id));
        self.stale.extend(stale);
        let outer = std::mem::take(&mut self.overlays);

        self.running.push(id);
        let mut cx = BuildCx { store: self, id, env, out: Vec::new(), owner: id, run, entries: Vec::new(), children: Vec::new(), messages: Vec::new() };
        let ((), reads) = state::tracking(scope, || view.build(&mut cx));
        let BuildCx { mut out, entries, children, messages, .. } = cx;
        self.running.pop();

        let mut overlays = std::mem::replace(&mut self.overlays, outer);
        for o in &mut overlays {
            o.owners.push(id);
            o.fresh = true;
        }
        let at = at.min(self.presented.len());
        self.presented.splice(at..at, overlays);
        out.iter_mut().for_each(|n| n.owners.push(id));
        let speaks = !messages.is_empty() || children.iter().any(|c| self.components.get(c).is_some_and(|c| c.speaks));
        if let Some(c) = self.components.get_mut(&id) {
            c.output = out.iter().map(Outline::of).collect();
            (c.reads, c.entries, c.children, c.messages, c.speaks) = (reads, entries, children, messages, speaks);
        }
        let mut above = Some(parent);
        while speaks && let Some(c) = above.and_then(|id| self.components.get_mut(&id)).filter(|c| !c.speaks) {
            c.speaks = true;
            above = Some(c.parent);
        }
        for c in old.iter().flat_map(|o| &o.children) {
            if self.components.get(c).is_some_and(|c| c.seen != run) {
                self.remove(*c);
            }
        }
        for e in old.iter().flat_map(|o| &o.entries) {
            self.drop_entry(*e, run);
        }
        out
    }

    /// Collects the state of a component and those inside it.
    fn take_states(&mut self, id: Id, out: &mut Vec<(Id, Vec<SlotId>)>) {
        let Some(c) = self.components.get_mut(&id) else { return };
        out.extend(c.asleep.drain().flat_map(|(_, states)| states));
        let children = c.children.clone();
        for id in &c.entries {
            if let Some(e) = self.entries.get_mut(id).filter(|e| !e.states.is_empty()) {
                out.push((*id, std::mem::take(&mut e.states)));
            }
        }
        children.into_iter().for_each(|c| self.take_states(c, out));
    }

    fn remove(&mut self, id: Id) {
        let Some(c) = self.components.remove(&id) else { return };
        self.released.extend(c.asleep.into_values().flatten().flat_map(|(_, states)| states));
        let scope = self.scope(id);
        scope.clear();
        c.reads.iter().for_each(|r| r.forget(scope));
        c.children.into_iter().for_each(|c| self.remove(c));
        c.entries.into_iter().for_each(|e| self.drop_entry(e, 0));
        self.presented.retain(|o| o.owners.last() != Some(&id));
        self.loose.remove(&id);
    }

    /// Drops an entry unless `run` used it.
    fn drop_entry(&mut self, id: Id, run: u64) {
        if self.entries.get(&id).is_none_or(|e| e.run == run) {
            return;
        }
        let Some(mut e) = self.entries.remove(&id) else { return };
        self.fields.remove(&id);
        self.schemes.retain(|(i, _)| *i != id);
        if let Some(container) = e.told.filter(|c| !self.running.contains(c)) {
            self.scope(container).mark(Mark::Build);
        }
        self.callbacks.extend(e.on_disappear.take());
        self.released.append(&mut e.states);
    }
    /// Frees the state of views that are gone, once they were told about it.
    /// Gives back all states, as the host is going away.
    pub fn release_all(&mut self) {
        self.release();
        let asleep = self.components.values_mut().flat_map(|c| std::mem::take(&mut c.asleep)).flat_map(|(_, rows)| rows).flat_map(|(_, states)| states);
        let states: Vec<SlotId> = self.entries.values_mut().flat_map(|e| std::mem::take(&mut e.states)).chain(asleep).collect();
        states.into_iter().for_each(state::release);
    }
    pub fn release(&mut self) {
        std::mem::take(&mut self.released).into_iter().for_each(state::release);
    }

    // Updating

    /// Builds the marked components in the tree again, except what is only
    /// built during layout.
    pub fn refresh(&mut self, root: &mut Node) {
        // Building one component can mark others: those inside it are reached
        // later in the same pass, the rest in the next one.
        for _ in 0..16 {
            self.refresh_node(root, Some(Affine::IDENTITY));
            let mut i = 0;
            while i < self.presented.len() {
                // What presents it goes first, as it may build it anew.
                let owner = self.presented[i].owners.last().copied();
                let presenter = owner.filter(|id| self.components.get(id).is_some_and(|c| c.output.is_empty()));
                if let Some(id) = presenter.filter(|id| self.scope(*id).needs() == Some(Mark::Build)) {
                    self.refresh_invisible(id);
                    continue;
                }
                // Something stays in its place meanwhile, because updating it
                // can present and dismiss others.
                let mut slot = Node::new(self.presented[i].id, Gone, vec![]);
                slot.owners.clone_from(&self.presented[i].owners);
                let mut overlay = std::mem::replace(&mut self.presented[i], slot);
                self.refresh_node(&mut overlay, Some(Affine::IDENTITY));
                if let Some(at) = self.presented.iter().position(|o| o.id == overlay.id) {
                    self.presented[at] = overlay;
                    i = at + 1;
                }
            }
            // What draws nothing, such as a closed sheet, is not in the tree.
            for (id, mark) in state::marked(self.host) {
                if mark == Mark::Build && self.components.get(&id).is_none_or(|c| c.output.is_empty()) {
                    self.refresh_invisible(id);
                }
            }
            if state::marked(self.host).iter().all(|(_, mark)| *mark == Mark::Layout) {
                break;
            }
        }
        // Those only had to be found by the search for what needs layout.
        state::marked(self.host).iter().filter(|(_, mark)| *mark == Mark::Layout).for_each(|(id, _)| self.scope(*id).clear());
    }

    fn refresh_invisible(&mut self, id: Id) {
        if self.scope(id).needs() != Some(Mark::Build) {
            return;
        }
        let Some(c) = self.components.get(&id) else { return self.scope(id).clear() };
        let (parent, seen, view, env) = (c.parent, c.seen, c.view.clone(), c.env.clone());
        let mut new = self.run(id, parent, seen, view, env);
        self.settle(&mut new, Vec::new());
        if !new.is_empty() {
            self.loose.insert(id, new);
            self.scope(parent).mark(Mark::Build);
        }
    }

    /// Updates what is below `n`, whose parent's space is placed at `outer` if it
    /// has been laid out. Returns whether anything changed, so that it needs layout.
    fn refresh_node(&mut self, n: &mut Node, outer: Option<Affine>) -> bool {
        // Nodes that were just built have no frame yet.
        let space = outer.filter(|_| n.frame != Rect::ZERO);
        let space = space.map(|o| o * Affine::translate(n.frame.origin().to_vec2()) * n.el.child_transform(n, n.frame.size(), &[]));
        let mut changed = n.el.wants_layout();
        let mut i = 0;
        while i < n.children.len() {
            // The outermost one goes first, as it may replace the others.
            let marked = |id: &&Id| self.scope(**id).needs() == Some(Mark::Build);
            if let Some(id) = n.children[i].owners.iter().rev().find(marked).copied() {
                changed = true;
                let has = |c: &&Node| c.owners.contains(&id);
                i -= n.children[..i].iter().rev().take_while(has).count();
                if !self.rebuild_children(n, i, id, space) {
                    // Its parent has to run too, and picks up the new nodes.
                    i += n.children[i..].iter().take_while(has).count();
                }
                continue;
            }
            if n.children[i].owners.first().is_none_or(|id| self.contains_marked(*id)) {
                changed |= self.refresh_node(&mut n.children[i], space);
            }
            i += 1;
        }
        if changed {
            n.forget_layout();
        }
        changed
    }

    /// Runs a component whose nodes start at `n.children[at]`. Returns false if
    /// the new ones do not fit there.
    fn rebuild_children(&mut self, n: &mut Node, at: usize, id: Id, space: Option<Affine>) -> bool {
        let Some(c) = self.components.get(&id) else {
            self.scope(id).clear();
            return true;
        };
        let (parent, seen, view, env) = (c.parent, c.seen, c.view.clone(), c.env.clone());
        let len = n.children[at..].iter().take_while(|c| c.owners.contains(&id)).count();
        // The components whose outermost view this one is share its nodes.
        let outer: Vec<Id> = n.children[at].owners.iter().skip_while(|o| **o != id).skip(1).copied().collect();
        let mut new = self.run(id, parent, seen, view, env);
        let like = |a: &Node, b: &Node| a.el.section() == b.el.section() && a.el.bar_slot() == b.el.bar_slot();
        let fits = new.len() == len && new.iter().zip(&n.children[at..]).all(|(a, b)| like(a, b));
        if !fits && !n.el.takes_any_number() {
            let mut rest = self.settle(&mut new, n.children.splice(at..at + len, []).collect());
            // Stay for now, so that they can fade out.
            rest.iter_mut().for_each(|r| r.owners = [&[id][..], &outer].concat());
            n.children.splice(at..at, rest);
            self.loose.insert(id, new);
            self.scope(parent).mark(Mark::Build);
            return false;
        }
        new.iter_mut().for_each(|n| n.owners.extend(&outer));
        let outlines: Vec<Outline> = new.iter().map(Outline::of).collect();
        let (first, count) = (n.children[at].id, new.len());
        let old = if count == len {
            n.children[at..at + len].swap_with_slice(&mut new);
            new
        } else {
            n.children.splice(at..at + len, new).collect()
        };
        let old = self.settle(&mut n.children[at..at + count], old);
        self.removed.push(Removed { nodes: old, from: n.id, at: space.map(|s| (s, n.el.allows_transition())) });
        for id in outer {
            if let Some(c) = self.components.get_mut(&id)
                && let Some(i) = c.output.iter().position(|o| o.id == first)
            {
                c.output.splice(i..i + len, outlines.iter().cloned());
            }
        }
        true
    }

    /// Whether a component inside `id`, or its layout, needs an update.
    fn contains_marked(&mut self, id: Id) -> bool {
        if self.marks_seen != state::mark_count() {
            self.marks_seen = state::mark_count();
            self.above_marked.clear();
            for (id, mark) in state::marked(self.host) {
                let mut next = if mark == Mark::Layout { Some(id) } else { self.components.get(&id).map(|c| c.parent) };
                while let Some(id) = next.filter(|id| self.above_marked.insert(*id)) {
                    next = self.components.get(&id).map(|c| c.parent);
                }
            }
        }
        self.above_marked.contains(&id)
    }

    // Reusing nodes

    /// Fills the placeholders in `new`, and in what was presented meanwhile,
    /// with nodes from `old`. Returns what is left of `old`.
    fn settle(&mut self, new: &mut [Node], mut old: Vec<Node>) -> Vec<Node> {
        let mut found = Found::default();
        let mut presented = std::mem::take(&mut self.presented);
        new.iter().chain(presented.iter().filter(|o| o.fresh)).for_each(|n| found.look_for(n));
        found.wanted.retain(|id| match self.loose.remove(id) {
            Some(nodes) => {
                found.components.insert(*id, nodes.into_iter().map(Some).collect());
                false
            }
            None => true,
        });
        found.take_from(&mut old);
        found.take_from(&mut self.stale);
        self.stale.clear();
        new.iter_mut().chain(presented.iter_mut().filter(|o| o.fresh)).for_each(|n| found.fill(n));
        presented.iter_mut().for_each(|o| o.fresh = false);
        self.presented = presented;
        old
    }
}

/// Holds the place of an overlay that is being updated.
struct Gone;
impl Element for Gone {}

#[derive(Default)]
struct Found {
    /// Components whose nodes are still to be found.
    wanted: IdSet,
    components: IdMap<Vec<Option<Node>>>,
    /// Nodes that build their children during layout, and want the old ones.
    containers: IdMap<Vec<Node>>,
}
impl Found {
    fn look_for(&mut self, n: &Node) {
        if let Some((id, _)) = n.placeholder {
            self.wanted.insert(id);
        } else if n.el.keeps_children() {
            self.containers.insert(n.id, Vec::new());
        }
        n.children.iter().for_each(|c| self.look_for(c));
    }
    fn take_from(&mut self, nodes: &mut Vec<Node>) {
        if self.wanted.is_empty() && self.containers.is_empty() {
            return;
        }
        let wanted = |n: &Node| n.owners.iter().find(|o| self.wanted.contains(o)).copied();
        let hits: Vec<(Id, Node)> = nodes.extract_if(.., |n| wanted(n).is_some()).filter_map(|n| Some((wanted(&n)?, n))).collect();
        for (id, n) in hits {
            self.components.entry(id).or_default().push(Some(n));
        }
        for n in nodes {
            if let Some(children) = self.containers.get_mut(&n.id) {
                *children = std::mem::take(&mut n.children);
            } else {
                self.take_from(&mut n.children);
            }
        }
    }
    fn fill(&mut self, n: &mut Node) {
        if let Some((id, i)) = n.placeholder {
            let real = self.components.get_mut(&id).and_then(|c| c.get_mut(i)).and_then(Option::take);
            let mut real = real.expect("the nodes of a skipped view are still in the tree");
            // Other components may have it as their outermost node now.
            real.owners.truncate(real.owners.iter().position(|o| *o == id).map_or(0, |at| at + 1));
            real.owners.extend(&n.owners[1..]);
            *n = real;
        } else if let Some(children) = self.containers.remove(&n.id) {
            n.children = children;
        } else {
            n.children.iter_mut().for_each(|c| self.fill(c));
        }
    }
}
