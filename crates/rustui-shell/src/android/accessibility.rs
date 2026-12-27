//! Lets TalkBack, Switch Access and UI tests find and use what is on screen.
//!
//! While one of them is on, Java has a copy of the [`AccessibilityTree`], since
//! Android asks for it on another thread. It gets a new one after a frame that
//! changed something.

use super::input::to_units;
use jni::objects::JValue;
use jni::{jni_sig, jni_str};
use rustui_core::accessibility::{
    AccessibilityAction, AccessibilityAdjustmentDirection, AccessibilityNode, AccessibilityNotification, AccessibilityTraits, AccessibilityTree, ContainerKind,
    Id,
};
use rustui_core::android_kit::{api_level, on_ui_thread, strings, system_service, with_activity};
use rustui_core::geometry::{Point, Rect};
use rustui_core::host::Host;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How often to tell about changes while something keeps moving.
const PATIENCE: Duration = Duration::from_millis(500);

/// What `Access.java` knows about a node besides the traits of RustUI, which are
/// the lower bits.
mod flags {
    pub const ELEMENT: i32 = 1 << 18;
    pub const ADJUSTABLE: i32 = 1 << 19;
    pub const ACTIVATABLE: i32 = 1 << 20;
    pub const SCROLLS: i32 = 1 << 21;
    pub const EXPANDED: i32 = 1 << 22;
    pub const COLLAPSED: i32 = 1 << 23;
    pub const FIELD: i32 = 1 << 24;
    pub const EDITABLE: i32 = 1 << 25;
    pub const SECURE: i32 = 1 << 26;
    pub const IN_USE: i32 = 1 << 27;
    pub const MULTILINE: i32 = 1 << 28;
    pub const CHECKED: i32 = 1 << 29;
}

static LISTENING: AtomicBool = AtomicBool::new(false);
/// Whether anything wants to know what is on screen.
pub fn set_listening(on: bool) {
    LISTENING.store(on, Ordering::Relaxed);
}

/// All nodes, as Java gets them.
#[derive(Clone, Default, PartialEq)]
struct Sent {
    numbers: Vec<i32>,
    texts: Vec<String>,
}
/// How far a scroll view is scrolled, in pixels.
#[derive(Clone, Copy, PartialEq)]
struct Scrolled {
    now: i32,
    /// What Android was told last.
    told: i32,
}
#[derive(Default)]
struct Known {
    /// Android's numbers for nodes, which stay the same as long as a node is there.
    numbers: HashMap<Id, i32>,
    last: i32,
    sent: Sent,
    scrolled: HashMap<i32, Scrolled>,
    screen: Option<Id>,
    at: Option<Instant>,
    /// The node that TalkBack is on.
    focused: Option<Id>,
    /// What the line around it looks like.
    look: Option<([f32; 4], f64)>,
    /// Where the app last wanted it to go.
    wanted: Option<Id>,
}
impl Known {
    fn number(&mut self, id: Id) -> i32 {
        *self.numbers.entry(id).or_insert_with(|| {
            self.last += 1;
            self.last
        })
    }
    /// The scroll views that have come to rest somewhere else, for which TalkBack
    /// waits after it has scrolled one.
    fn take_scrolled(&mut self, tree: &AccessibilityTree, scale: f64, resting: bool) -> Vec<i32> {
        let (mut all, mut moved) = (HashMap::new(), Vec::new());
        let mut look = |n: &AccessibilityNode| {
            let Some((offset, _)) = n.scroll_progress() else { return };
            let (id, now) = (self.number(n.id), (offset * scale).round() as i32);
            let before = self.scrolled.get(&id).copied().unwrap_or(Scrolled { now, told: now });
            let arrived = now != before.told && (resting || now == before.now);
            if arrived {
                moved.push(id);
            }
            all.insert(id, Scrolled { now, told: if arrived { now } else { before.told } });
        };
        tree.nodes.iter().for_each(|n| n.walk(&mut look));
        self.scrolled = all;
        moved
    }
    fn id(&self, number: i32) -> Option<Id> {
        self.numbers.iter().find(|(_, n)| **n == number).map(|(id, _)| *id)
    }
}
thread_local! {
    static KNOWN: RefCell<Known> = RefCell::default();
}

/// Shows which element TalkBack is on, as what Android draws for that is behind the
/// picture. Call it after each frame.
pub fn outline(host: &mut Host) {
    if !LISTENING.load(Ordering::Relaxed) {
        return;
    }
    if let Some((id, (color, width))) = KNOWN.with_borrow(|k| k.focused.zip(k.look)) {
        host.outline(id, color, width);
    }
}
/// The colour of that line and its width in points, which the screen reader chooses.
fn look() -> ([f32; 4], f64) {
    /// What Android used before it could be asked.
    const USUAL: ([f32; 4], f64) = ([0.224, 0.71, 0.0, 0.75], 4.0);
    if api_level() < 31 {
        return USUAL;
    }
    let found = with_activity(|env, activity| {
        let manager = system_service(env, activity, "accessibility")?;
        let color = env.call_method(&manager, jni_str!("getAccessibilityFocusColor"), jni_sig!("()I"), &[])?.i()?;
        let width = env.call_method(&manager, jni_str!("getAccessibilityFocusStrokeWidth"), jni_sig!("()I"), &[])?.i()?;
        let resources = env.call_method(activity, jni_str!("getResources"), jni_sig!("()Landroid/content/res/Resources;"), &[])?.l()?;
        let metrics = env.call_method(&resources, jni_str!("getDisplayMetrics"), jni_sig!("()Landroid/util/DisplayMetrics;"), &[])?.l()?;
        let density = env.get_field(&metrics, jni_str!("density"), jni_sig!("F"))?.f()?;
        let [a, r, g, b] = color.to_be_bytes().map(|v| f32::from(v) / 255.0);
        Ok(([r, g, b, a], f64::from(width) / f64::from(density)))
    });
    found.unwrap_or(USUAL)
}

/// Tells Android what has changed. Call it after each frame, with whether
/// everything is where it is going to stay for now.
pub fn sync(host: &mut Host, scale: f64, resting: bool) {
    for (note, words) in host.take_accessibility_notifications() {
        if matches!(note, AccessibilityNotification::Says(_)) {
            say(words);
        }
    }
    if !LISTENING.load(Ordering::Relaxed) {
        return KNOWN.with_borrow_mut(|k| k.sent = Sent::default());
    }
    if !resting && KNOWN.with_borrow(|k| k.at.is_some_and(|t| t.elapsed() < PATIENCE)) {
        return;
    }
    let tree = host.accessibility();
    KNOWN.with_borrow_mut(|known| {
        known.at = Some(Instant::now());
        let mut new = Sent::default();
        tree.nodes.iter().for_each(|n| add(n, -1, scale, known, &mut new));
        let wanted = tree.wanted_focus(known.focused);
        let target = wanted.filter(|w| known.wanted != Some(*w)).map_or(-1, |w| known.number(w));
        known.wanted = wanted;
        let new_screen = known.screen.replace(tree.screen).is_some_and(|s| s != tree.screen);
        let scrolled = known.take_scrolled(&tree, scale, resting);
        if new == known.sent && target < 0 && !new_screen && scrolled.is_empty() {
            return;
        }
        known.numbers.retain(|id, _| tree.node(*id).is_some());
        known.sent = new.clone();
        on_ui_thread(move |env, activity| {
            let numbers = env.new_int_array(new.numbers.len())?;
            numbers.set_region(env, 0, &new.numbers)?;
            let texts = strings(env, &new.texts)?;
            let moved = env.new_int_array(scrolled.len())?;
            moved.set_region(env, 0, &scrolled)?;
            let arguments = [JValue::Object(&numbers), JValue::Object(&texts), JValue::Bool(new_screen), JValue::Object(&moved), JValue::Int(target)];
            env.call_method(activity, jni_str!("showNodes"), jni_sig!("([I[Ljava/lang/String;Z[II)V"), &arguments)?;
            Ok(())
        });
    });
}

fn add(n: &AccessibilityNode, parent: i32, scale: f64, known: &mut Known, to: &mut Sent) {
    let id = known.number(n.id);
    let field = n.field.as_deref();
    let traits = field.map(|f| f.traits());
    let is_toggle = n.traits.contains(AccessibilityTraits::IS_TOGGLE);
    let own = [
        (n.is_element(), flags::ELEMENT),
        (n.is_adjustable(), flags::ADJUSTABLE),
        (n.is_activatable(), flags::ACTIVATABLE),
        (n.container == Some(ContainerKind::Scroll), flags::SCROLLS),
        (n.expanded == Some(true), flags::EXPANDED),
        (n.expanded == Some(false), flags::COLLAPSED),
        (field.is_some(), flags::FIELD),
        (traits.is_some_and(|t| t.editable), flags::EDITABLE),
        (traits.is_some_and(|t| t.secure), flags::SECURE),
        (traits.is_some_and(|t| t.multiline), flags::MULTILINE),
        (field.is_some_and(|f| f.is_focused()), flags::IN_USE),
        (is_toggle && n.value == "1", flags::CHECKED),
    ];
    let bits = own.iter().filter(|f| f.0).fold(n.traits.bits() as i32, |all, f| all | f.1);
    let r = n.visible_frame();
    let pixels = |v: f64| (v * scale).round() as i32;
    let scrolled = n.scroll_progress().map_or((0, 0), |(offset, most)| (pixels(offset), pixels(most)));
    let (start, end) = field.map_or(scrolled, |f| {
        let (text, selection) = (f.text(), f.selection());
        (to_units(&text, selection.start), to_units(&text, selection.end))
    });
    to.numbers.extend([id, parent, bits, pixels(r.x0), pixels(r.y0), pixels(r.x1), pixels(r.y1), start, end, n.actions().count() as i32]);
    let value = match field {
        Some(f) if traits.is_some_and(|t| t.secure) => "•".repeat(f.text().chars().count()),
        Some(f) => f.text(),
        None => n.value.clone(),
    };
    let is_empty = field.is_some_and(|f| f.text().is_empty());
    let label = if is_empty && n.label.is_empty() { &n.value } else { &n.label };
    to.texts.extend([label.clone(), value, n.hint.clone(), n.identifier.clone()]);
    to.texts.extend(n.actions().map(String::from));
    n.children.iter().for_each(|c| add(c, id, scale, known, to));
}

/// Has TalkBack say something.
fn say(words: String) {
    if words.is_empty() {
        return;
    }
    on_ui_thread(move |env, activity| {
        let words = env.new_string(words)?;
        env.call_method(activity, jni_str!("say"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&words)])?;
        Ok(())
    });
}

/// Does what was asked of a node. The numbers are those of `Access.java`.
pub fn perform(host: &mut Host, node: i32, action: i32, argument: i32, time: f64) {
    let Some(id) = KNOWN.with_borrow(|k| k.id(node)) else { return };
    let action = match action {
        0 | 11 => AccessibilityAction::Activate,
        1 => AccessibilityAction::Adjust(AccessibilityAdjustmentDirection::Increment),
        2 => AccessibilityAction::Adjust(AccessibilityAdjustmentDirection::Decrement),
        3 => AccessibilityAction::ScrollPage(None, true),
        4 => AccessibilityAction::ScrollPage(None, false),
        5 => AccessibilityAction::ScrollToVisible,
        6 | 7 => AccessibilityAction::Focus(action == 6),
        8 => AccessibilityAction::Custom(argument.max(0) as usize),
        _ => return,
    };
    match action {
        AccessibilityAction::Focus(true) => {
            let look = look();
            KNOWN.with_borrow_mut(|k| (k.focused, k.look) = (Some(id), Some(look)));
            let is_cut = |tree: &AccessibilityTree| tree.node(id).is_some_and(|n| n.visible_frame().size() != n.frame.size());
            if is_cut(&host.accessibility()) {
                host.perform(id, AccessibilityAction::ScrollToVisible, time);
            }
        }
        AccessibilityAction::Focus(false) => KNOWN.with_borrow_mut(|k| k.focused = k.focused.filter(|f| *f != id)),
        _ => {}
    }
    match host.perform(id, action, time) {
        Some(words) => say(words),
        None if action == AccessibilityAction::Activate => touch(host, id, time),
        None => {}
    }
}
/// Touches a node that does nothing by itself when it is activated.
fn touch(host: &mut Host, id: Id, time: f64) {
    /// No finger has this number.
    const NOBODY: u64 = u64::MAX;
    let tree: Rc<AccessibilityTree> = host.accessibility();
    let Some(n) = tree.node(id) else { return };
    let shown: Rect = n.visible_frame();
    let at: Point = n.point.unwrap_or(if shown.is_zero_area() { n.frame } else { shown }.center());
    host.touch_down(NOBODY, at, time);
    host.touch_up(NOBODY, at, time);
}
/// Replaces the text of a field.
pub fn write(host: &mut Host, node: i32, text: &str) {
    let Some(id) = KNOWN.with_borrow(|k| k.id(node)) else { return };
    if let Some(field) = host.accessibility().node(id).and_then(|n| n.field.clone()) {
        field.replace(0..field.text().len(), text);
    }
}
