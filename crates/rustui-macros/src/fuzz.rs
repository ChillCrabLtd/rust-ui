//! Random code for the macros. Whatever is written in `ui!` has to end in code
//! or in a message, and never in a panic, as that says nothing about where the
//! mistake is.
//!
//! `RUSTUI_FUZZ=1000000 cargo test -p rustui-macros` takes longer.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use quote::ToTokens;
use std::panic::catch_unwind;

const WORDS: &[&str] = &[
    "Text",
    "VStack",
    "HStack",
    "Button",
    "ForEach",
    "List",
    "Section",
    "Image",
    "Picker",
    "NavigationLink",
    "Chart",
    "Canvas",
    "Tab",
    "TabView",
    "Card",
    "AnyLayout",
    "KeyframeTrack",
    "PhaseAnimator",
    "KeyframeAnimator",
    "ContentUnavailableView",
    "AsyncImage",
    "Color",
    "Font",
    "Stepper",
    "TextField",
    "Gauge",
    "self",
    "count",
    "item",
    "if",
    "else",
    "let",
    "match",
    "for",
    "in",
    "move",
    "async",
    "withAnimation",
    "completion",
    "label",
    "footer",
    "placeholder",
    "message",
    "mut",
    "ref",
    "Some",
    "None",
    "spacing",
    "alignment",
    "isPresented",
    "selection",
    "text",
    "value",
    "format",
    "role",
    "systemImage",
    "padding",
    "font",
    "frame",
    "background",
    "overlay",
    "sheet",
    "alert",
    "task",
    "onTapGesture",
    "onChange",
    "of",
    "by",
    "gesture",
    "searchable",
    "environment",
    "toolbar",
    "id",
    "destructive",
    "leading",
    "red",
    "body",
    "_",
];
const REST: &[&str] = &[
    ".",
    ",",
    ":",
    ";",
    "$",
    "|",
    "=",
    "=>",
    "==",
    "..",
    "..=",
    "&",
    "+",
    "-",
    "*",
    "!",
    "?",
    "#",
    "<",
    ">",
    "::",
    "||",
    "&&",
    "+=",
    "\"a {self.count} b\"",
    "\"{item.name}\"",
    "\"{\"",
    "\"{}\"",
    "\"{a:.2}\"",
    "\"\"",
    "1",
    "2.5",
    "'c'",
    "'a",
    "0.1",
    "true",
];

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 8) as usize % n
    }
    fn tokens(&mut self, depth: usize) -> TokenStream {
        let mut out = TokenStream::new();
        for _ in 0..self.below(9) {
            match self.below(10) {
                0..=2 if depth > 0 => {
                    let delimiter = [Delimiter::Parenthesis, Delimiter::Brace, Delimiter::Brace, Delimiter::Bracket][self.below(4)];
                    out.extend([TokenTree::from(Group::new(delimiter, self.tokens(depth - 1)))]);
                }
                3..=6 => out.extend(parse(WORDS[self.below(WORDS.len())])),
                _ => out.extend(parse(REST[self.below(REST.len())])),
            }
        }
        out
    }
    /// Changes something that is right in one place.
    fn spoiled(&mut self, code: TokenStream) -> TokenStream {
        let mut all: Vec<TokenTree> = code.into_iter().collect();
        if all.is_empty() {
            return self.tokens(1);
        }
        let at = self.below(all.len());
        match (&all[at], self.below(4)) {
            (TokenTree::Group(g), 1..) => {
                let inner = self.spoiled(g.stream());
                all[at] = Group::new(g.delimiter(), inner).into();
            }
            (_, 0 | 1) => _ = all.remove(at),
            (_, 2) => {
                let other = self.below(all.len());
                all.swap(at, other);
            }
            _ => {
                let new = self.tokens(1);
                all.splice(at..at, new);
            }
        }
        all.into_iter().collect()
    }
}
fn parse(text: &str) -> TokenStream {
    // A quote alone would start a letter.
    text.parse().unwrap_or_default()
}

const RIGHT: &str = r#"
    NavigationStack(path: $path) {
        let total = self.items.len();
        List(selection: $chosen) {
            ForEach(self.items.get(), id: |i| i.id) { |item|
                Row(title: item.name, count: 3).swipeActions(edge: .leading) { Button("Pin", systemImage: "pin") { self.pin(item.id) } }
            }
            if let Some(note) = self.note.get() && total > 2 { Text("{note.title:?}: {total}").font(.system(size: 12, weight: .bold)) } else { ProgressView() }
            match self.state.get() { State::Ready(x) if x > 1 => Text("a") State::Off => { Text("b") Divider() } _ => EmptyRow() }
            for (i, x) in list.iter().enumerate() { Text("{i}{x}") }
        }
        .alert("Sure?", isPresented: $asks) { Button("Yes", role: .destructive) { withAnimation(.snappy) { self.items = vec![] } completion: { self.done += 1 } } } message: { Text("No way back") }
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: self.query.get()) { sleep(1).await; self.found = None }
        .background(if self.on { .red } else { .blue.opacity(0.5) }, in: .rect(cornerRadius: 8))
    }
"#;

fn runs() -> u64 {
    std::env::var("RUSTUI_FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(4000)
}
/// Runs `expand` on code made from each number, and says which made it panic.
fn each(make: impl Fn(&mut Random) -> TokenStream, expand: fn(TokenStream) -> TokenStream) {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut failed = None;
    for seed in 1..=runs() {
        let code = make(&mut Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1));
        let text = code.to_string();
        if let Err(e) = catch_unwind(|| expand(code)) {
            let why = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            failed = Some(format!("run {seed}: {why}\n{text}"));
            break;
        }
    }
    std::panic::set_hook(hook);
    assert!(failed.is_none(), "{}", failed.unwrap_or_default());
}

#[test]
fn any_code_is_answered() {
    each(|r| r.tokens(4), crate::builder::expand);
    let right: TokenStream = RIGHT.parse().unwrap();
    crate::builder::expand(right.clone());
    each(
        |r| {
            let mut code = right.clone();
            for _ in 0..=r.below(3) {
                code = r.spoiled(code);
            }
            code
        },
        crate::builder::expand,
    );
}

#[test]
fn any_struct_is_answered() {
    let view: TokenStream = quote::quote!(
        pub struct Card<C: View> {
            title: String,
            #[state(0)]
            n: i32,
            #[binding]
            on: bool,
            #[environment(Key)]
            k: f64,
            #[state_object(Model::new(&title))]
            model: Model,
            #[app_storage("a", 1)]
            a: i32,
            #[gesture_state(1.0, reset: .bouncy)]
            g: f64,
            content: C,
        }
    );
    let model = quote::quote!(
        #[derive(Default, Debug)]
        pub struct Cart {
            items: Vec<String>,
            #[observation_ignored]
            log: Log,
        }
    );
    let answer = |r: syn::Result<TokenStream>| r.unwrap_or_else(|e| e.to_compile_error());
    let view_of: fn(TokenStream) -> TokenStream = |ts| crate::view::expand(TokenStream::new(), ts).unwrap_or_else(|e| e.to_compile_error());
    let model_of: fn(TokenStream) -> TokenStream = |ts| crate::observable::expand(ts).unwrap_or_else(|e| e.to_compile_error());
    assert!(!answer(crate::view::expand(TokenStream::new(), view.clone())).to_token_stream().is_empty());
    each(|r| r.spoiled(view.clone()), view_of);
    each(|r| r.spoiled(model.clone()), model_of);
}
