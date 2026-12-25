//! In debug builds, shows a panic on the screen instead of closing the app.
//! Release builds end, as other apps do.

use rustui_core::animation::Animation;
use rustui_core::geometry::HorizontalAlignment;
use rustui_core::host::Host;
use rustui_core::state;
use rustui_core::style::{Color, Font, FontWeight};
use rustui_core::view::AnyView;
use rustui_core::views::*;
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Clone, Default)]
struct Panic {
    message: String,
    /// File, line and column.
    place: String,
}
/// What to do after a panic.
#[derive(Clone, Copy, PartialEq)]
pub enum Answer {
    GoOn,
    StartAgain,
}

thread_local! {
    static LAST: RefCell<Panic> = RefCell::default();
    static FAILED: Cell<bool> = const { Cell::new(false) };
    static ANSWER: Cell<Option<Answer>> = const { Cell::new(None) };
}

/// Remembers what panics say. The usual message is printed as well.
pub fn listen() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.payload_as_str().unwrap_or("the app panicked").to_string();
        let place = info.location().map(|l| l.to_string()).unwrap_or_default();
        LAST.set(Panic { message, place });
        print(info);
    }));
}
/// Runs a part of the app. Whatever happens, the caller goes on.
pub fn guard<R>(f: impl FnOnce() -> R) -> Option<R> {
    let result = catch_unwind(AssertUnwindSafe(f));
    if result.is_err() {
        FAILED.set(true);
        state::request_repaint();
    }
    result.ok()
}
/// Whether something has panicked since the last time.
pub fn has_failed() -> bool {
    FAILED.replace(false)
}
/// The button that was used.
pub fn answer() -> Option<Answer> {
    ANSWER.take()
}

/// A host that shows the last panic.
pub fn screen(code_is_watched: bool) -> Host {
    let panic = LAST.take();
    // What it interrupted would otherwise go on here.
    let mut host = Host::new(move || AnyView::new(explanation(panic.clone(), code_is_watched)));
    host.recover();
    host
}
fn explanation(panic: Panic, code_is_watched: bool) -> impl rustui_core::view::View {
    let then = if code_is_watched { "Correct the code and save it, and the app goes on." } else { "The log has more about it." };
    let button = |title: &'static str, answer| {
        Button(title.to_string(), move || {
            ANSWER.set(Some(answer));
            state::request_repaint();
        })
        .button_style(ButtonStyle::BORDERED)
    };
    let text = VStack((
        Image::system("exclamationmark.triangle").font(Font::LARGE_TITLE).foreground_style(Color::RED),
        Text("The app panicked".to_string()).font(Font::TITLE2.bold()),
        Text(panic.message).font(Font::BODY),
        Text(panic.place).font(Font::CALLOUT.weight(FontWeight::SEMIBOLD)).foreground_style(Color::RED),
        Text(then.to_string()).font(Font::CALLOUT).foreground_style(Color::SECONDARY),
        HStack((button("Go on", Answer::GoOn), button("Start again", Answer::StartAgain))).spacing(12),
    ));
    let text = text
        .alignment(HorizontalAlignment::LEADING)
        .spacing(16)
        .frame(Frame::new().max_width(f64::INFINITY).alignment(rustui_core::geometry::Alignment::LEADING));
    ScrollView(text.padding(24)).animation(Animation::DEFAULT, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustui_core::accessibility::AccessibilityAction;
    use rustui_core::geometry::{Insets, Size};
    use rustui_core::state::State;

    #[test]
    fn an_app_goes_on_after_a_panic() {
        listen();
        let (taps, broken) = (State::new(0), State::new(false));
        let mut app = Host::new(move || {
            assert!(!broken.get(), "the body is broken");
            VStack((Button(format!("Tapped {}", taps.get()), move || taps.set(taps.get() + 1)), Button("Break", || panic!("the action is broken"))))
        });
        let tap = |app: &mut Host, name: &str| {
            app.resize(Size::new(400.0, 800.0), Insets::ZERO);
            app.frame(0.0);
            let id = app.accessibility().element(name).unwrap_or_else(|| panic!("no {name}")).id;
            app.perform(id, AccessibilityAction::Activate, 0.0);
            app.frame(1.0);
        };
        tap(&mut app, "Tapped 0");
        assert!(guard(|| tap(&mut app, "Break")).is_none() && has_failed());
        app.recover();
        tap(&mut app, "Tapped 1");

        broken.set(true);
        assert!(guard(|| _ = app.frame(2.0)).is_none() && has_failed());
        let mut shown = screen(true);
        tap(&mut shown, "the body is broken");
        assert!(shown.accessibility().elements().iter().any(|e| e.label.starts_with("crates/rustui-shell/src/crash.rs:")));
        tap(&mut shown, "Go on");
        assert!(answer() == Some(Answer::GoOn));
        broken.set(false);
        app.recover();
        tap(&mut app, "Tapped 2");
        assert!(app.accessibility().element("Tapped 3").is_some());
    }
}
