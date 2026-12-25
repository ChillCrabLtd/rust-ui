//! How views keep their identity, and so their state, when an app goes on with
//! new code: see `cargo rustui ios --hot`. Only in debug builds.
//!
//! An identity follows from where a view is and of what type it is, which
//! contains the types of everything in it. A small change of a `body` can so
//! change it for many. Therefore the first update with new code compares each
//! component with its old version: the first `Counter` there stays the first
//! `Counter`, the second the second, wherever they are now.

use crate::component::Component;
use crate::element::{Id, IdMap, IdSet, Store};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Default)]
pub(crate) struct Moved {
    /// Whether this is that first update.
    pub code_is_new: bool,
    /// What is left of the components that were in each, by the name of their
    /// type, and what was looked for already, by the number of the run.
    old: HashMap<(u64, &'static str), VecDeque<Id>>,
    met: HashSet<(u64, Id)>,
    /// The identities they would have now, and the ones they have kept.
    kept: IdMap<Id>,
    taken: IdSet,
}

/// Without what is in it: `List<..>` and `List`.
pub(crate) fn name_of<T>() -> &'static str {
    let name = std::any::type_name::<T>();
    name.split('<').next().unwrap_or(name)
}

impl Store {
    /// Remembers what was in a component that runs again.
    pub fn compare_with(&mut self, old: &Component, run: u64) {
        if self.moved.code_is_new {
            for child in &old.children {
                if let Some(c) = self.components.get(child) {
                    self.moved.old.entry((run, c.name)).or_default().push_back(*child);
                }
            }
        }
    }
    pub fn end_new_code(&mut self) {
        let m = &mut self.moved;
        m.code_is_new = false;
        m.old.clear();
        m.met.clear();
    }

    /// The identity of a component that would be `natural` by itself.
    pub fn identity_of(&mut self, natural: Id, run: u64, name: &'static str) -> Id {
        let m = &mut self.moved;
        if m.code_is_new
            && m.met.insert((run, natural))
            && let Some(old) = m.old.get_mut(&(run, name)).and_then(VecDeque::pop_front)
        {
            m.kept.insert(natural, old);
            m.taken.insert(old);
            return old;
        }
        match m.kept.get(&natural) {
            Some(kept) => *kept,
            // Something else has it.
            None if m.taken.contains(&natural) => natural.child("new"),
            None => natural,
        }
    }
}
