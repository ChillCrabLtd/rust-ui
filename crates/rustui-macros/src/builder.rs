//! Translates SwiftUI-like syntax to plain rustui calls, token by token.

use proc_macro2::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree as T};
use quote::{ToTokens, format_ident, quote};
use std::collections::BTreeSet;
use syn::{Error, Result};

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let views = views(input)?;
    Ok(quote!({ #views }))
}

struct Parser {
    tokens: Vec<T>,
    at: usize,
}

impl Parser {
    fn new(ts: TokenStream) -> Self {
        Parser { tokens: ts.into_iter().collect(), at: 0 }
    }
    fn peek(&self) -> Option<&T> {
        self.tokens.get(self.at)
    }
    fn look(&self, n: usize) -> Option<&T> {
        self.tokens.get(self.at + n)
    }
    fn next(&mut self) -> Option<T> {
        let t = self.tokens.get(self.at).cloned();
        self.at += 1;
        t
    }
    fn done(&self) -> bool {
        self.at >= self.tokens.len()
    }
    fn group(&mut self, d: Delimiter) -> Option<Group> {
        match self.peek() {
            Some(T::Group(g)) if g.delimiter() == d => {
                let g = g.clone();
                self.at += 1;
                Some(g)
            }
            _ => None,
        }
    }
    fn word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(T::Ident(i)) if i == w)
    }
    fn span(&self) -> Span {
        self.peek().or(self.tokens.last()).map_or(Span::call_site(), |t| t.span())
    }
    /// Everything up to the next brace group.
    fn until_brace(&mut self) -> TokenStream {
        let mut out = TokenStream::new();
        while let Some(t) = self.peek() {
            if matches!(t, T::Group(g) if g.delimiter() == Delimiter::Brace) {
                break;
            }
            out.extend(self.next());
        }
        out
    }
}

fn is_punct(t: Option<&T>, c: char) -> bool {
    matches!(t, Some(T::Punct(p)) if p.as_char() == c)
}
fn ident(t: Option<&T>) -> Option<&Ident> {
    if let Some(T::Ident(i)) = t { Some(i) } else { None }
}
fn is_type_name(i: &Ident) -> bool {
    i.to_string().starts_with(|c: char| c.is_ascii_uppercase())
}

/// `camelCase` to `snake_case`; names already in Rust style are unchanged.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}
fn renamed(i: &Ident) -> Ident {
    Ident::new_raw_if_needed(&snake(&i.to_string()), i.span())
}
trait RawIdent {
    fn new_raw_if_needed(s: &str, span: Span) -> Ident;
}
impl RawIdent for Ident {
    fn new_raw_if_needed(s: &str, span: Span) -> Ident {
        match s.strip_prefix("r#") {
            Some(raw) => Ident::new_raw(raw, span),
            None => Ident::new(s, span),
        }
    }
}

// Views

/// A sequence of views, combined the way SwiftUI's ViewBuilder does.
fn views(ts: TokenStream) -> Result<TokenStream> {
    let mut p = Parser::new(ts);
    let mut lets = TokenStream::new();
    let mut items = Vec::new();
    while !p.done() {
        if is_punct(p.peek(), ';') || is_punct(p.peek(), ',') {
            p.at += 1;
        } else if p.word("let") {
            let mut statement = TokenStream::new();
            loop {
                let Some(t) = p.next() else { return Err(Error::new(p.span(), "this `let` needs a `;`")) };
                let end = is_punct(Some(&t), ';');
                statement.extend([t]);
                if end {
                    break;
                }
            }
            lets.extend(rust(statement)?);
        } else {
            items.push(view(&mut p)?);
        }
    }
    let combined = combine(items);
    Ok(if lets.is_empty() { combined } else { quote!({ #lets #combined }) })
}

fn combine(mut items: Vec<TokenStream>) -> TokenStream {
    const MAX: usize = 12;
    while items.len() > MAX {
        items = items.chunks(MAX).map(|c| quote!((#(#c,)*))).collect();
    }
    match &items[..] {
        [] => quote!(()),
        [one] => one.clone(),
        many => quote!((#(#many,)*)),
    }
}

fn view(p: &mut Parser) -> Result<TokenStream> {
    if p.word("if") {
        return conditional(p);
    }
    if p.word("match") {
        return match_view(p);
    }
    if p.word("for") {
        p.at += 1;
        let mut pattern = TokenStream::new();
        while !p.word("in") {
            pattern.extend([p.next().ok_or_else(|| Error::new(Span::call_site(), "expected `in`"))?]);
        }
        p.at += 1;
        let items = rust(p.until_brace())?;
        let body = brace(p, "a loop body")?;
        // Plain loops have nothing but the position to identify items by.
        let f = closure(quote!(|(_, #pattern)|), views(body.stream())?);
        return Ok(quote!(::rustui::views_api::ForEachBy(::core::iter::Iterator::enumerate(::core::iter::IntoIterator::into_iter(#items)), |(i, _)| *i, #f)));
    }
    if let Some(g) = p.group(Delimiter::Brace) {
        let inner = g.stream();
        let start = quote!({ #inner });
        return postfix(p, start);
    }
    let start = primary(p)?;
    postfix(p, start)
}

fn brace(p: &mut Parser, what: &str) -> Result<Group> {
    let span = p.span();
    p.group(Delimiter::Brace).ok_or_else(|| Error::new(span, format!("expected {what} in braces")))
}

fn conditional(p: &mut Parser) -> Result<TokenStream> {
    p.at += 1;
    let condition = rust(p.until_brace())?;
    let yes = views(brace(p, "the views to show")?.stream())?;
    if !p.word("else") {
        return Ok(quote!(if #condition { ::core::option::Option::Some(#yes) } else { ::core::option::Option::None }));
    }
    p.at += 1;
    let no = if p.word("if") { conditional(p)? } else { views(brace(p, "the views to show otherwise")?.stream())? };
    Ok(quote!(if #condition { ::rustui::view::Either::Left(#yes) } else { ::rustui::view::Either::Right(#no) }))
}

fn match_view(p: &mut Parser) -> Result<TokenStream> {
    p.at += 1;
    let subject = rust(p.until_brace())?;
    let body = brace(p, "match arms")?;
    let mut q = Parser::new(body.stream());
    let mut arms = Vec::new();
    while !q.done() {
        let mut pattern = TokenStream::new();
        while !(is_punct(q.peek(), '=') && is_punct(q.look(1), '>')) {
            pattern.extend([q.next().ok_or_else(|| Error::new(body.span(), "expected `=>`"))?]);
        }
        q.at += 2;
        let value = match q.group(Delimiter::Brace) {
            Some(g) => views(g.stream())?,
            None => view(&mut q)?,
        };
        if is_punct(q.peek(), ',') {
            q.at += 1;
        }
        arms.push((pattern, value));
    }
    let last = arms.len().saturating_sub(1);
    let arms = arms.into_iter().enumerate().map(|(i, (pattern, value))| {
        let mut wrapped = if i == last { value } else { quote!(::rustui::view::Either::Left(#value)) };
        for _ in 0..i {
            wrapped = quote!(::rustui::view::Either::Right(#wrapped));
        }
        quote!(#pattern => #wrapped,)
    });
    Ok(quote!(match #subject { #(#arms)* }))
}

/// The head of a view expression: a constructor, a path, or a call.
fn primary(p: &mut Parser) -> Result<TokenStream> {
    let span = p.span();
    let Some(first) = ident(p.peek()).cloned() else {
        return Err(Error::new(span, "expected a view"));
    };
    p.at += 1;
    let mut path = first.to_token_stream();
    let mut last = first.clone();
    let mut simple = true;
    while is_punct(p.peek(), ':') && is_punct(p.look(1), ':') {
        path.extend([p.next(), p.next()].into_iter().flatten());
        let Some(next) = ident(p.peek()).cloned() else { return Err(Error::new(p.span(), "expected a name after `::`")) };
        p.at += 1;
        path.extend([T::Ident(next.clone())]);
        last = next;
        simple = false;
    }
    if simple && let Some(ts) = static_member(&first, p)? {
        return Ok(ts);
    }
    let args = p.group(Delimiter::Parenthesis);
    if !is_type_name(&last) {
        // A local variable, `self`, or a function that returns a view.
        return Ok(match args {
            Some(g) => {
                let args = rust(g.stream())?;
                quote!(#path(#args))
            }
            None => path,
        });
    }
    let mut trailing = p.group(Delimiter::Brace);
    let mut label = None;
    if trailing.is_some() && p.word("label") && is_punct(p.look(1), ':') {
        p.at += 2;
        label = Some(brace(p, "a label")?);
    }
    if args.is_none() && trailing.is_none() {
        return Ok(path);
    }
    let args = match &args {
        Some(g) => arguments(g.stream()),
        None => Vec::new(),
    };
    let name = last.to_string();
    let path = if simple { quote!(#first) } else { path };
    constructor(&name, path, args, trailing.take(), label)
}

/// `Color.blue` and `Font.system(..)`, written with a dot as in Swift.
fn static_member(ty: &Ident, p: &mut Parser) -> Result<Option<TokenStream>> {
    const TYPES: &[&str] = &["Color", "Font", "Animation", "Edge", "Alignment", "FontWeight", "Axis", "Transition", "ImageResource", "LocalizedStringResource"];
    if !TYPES.contains(&ty.to_string().as_str()) || !is_punct(p.peek(), '.') {
        return Ok(None);
    }
    let Some(name) = ident(p.look(1)).cloned() else { return Ok(None) };
    p.at += 2;
    member(ty.to_token_stream(), &name, p.group(Delimiter::Parenthesis)).map(Some)
}

/// `Type::NAME` or `Type::name(args)`.
fn member(ty: TokenStream, name: &Ident, args: Option<Group>) -> Result<TokenStream> {
    let args = args.map(|g| arguments(g.stream())).unwrap_or_default();
    if args.is_empty() {
        let c = Ident::new(&snake(&name.to_string()).to_uppercase(), name.span());
        return Ok(quote!(#ty::#c));
    }
    let f = renamed(name);
    // `Font.system(size:weight:)` has no direct counterpart.
    let (own, rest): (Vec<_>, Vec<_>) = args.into_iter().partition(|a| !(f == "system" && a.label("weight")));
    let own = own.iter().map(|a| a.value("", "")).collect::<Result<Vec<_>>>()?;
    let rest = rest.iter().map(|a| a.value("weight", "")).collect::<Result<Vec<_>>>()?;
    Ok(quote!(#ty::#f(#(#own),*)#(.weight(#rest))*))
}

struct Arg {
    label: Option<Ident>,
    value: TokenStream,
}
impl Arg {
    fn label(&self, l: &str) -> bool {
        self.label.as_ref().is_some_and(|i| snake(&i.to_string()) == l)
    }
    fn name(&self) -> String {
        self.label.as_ref().map(|i| snake(&i.to_string())).unwrap_or_default()
    }
    /// The argument as Rust, resolving `.name` for the position it is in.
    fn value(&self, callee: &str, label: &str) -> Result<TokenStream> {
        let label = if label.is_empty() { self.name() } else { label.to_string() };
        argument(self.value.clone(), dot_type(callee, &label))
    }
}

/// Splits on commas, leaving those between closure bars alone.
fn arguments(ts: TokenStream) -> Vec<Arg> {
    let mut out = Vec::new();
    let mut p = Parser::new(ts);
    while !p.done() {
        let mut label = None;
        if ident(p.peek()).is_some() && is_punct(p.look(1), ':') && !is_punct(p.look(2), ':') {
            label = ident(p.peek()).cloned();
            p.at += 2;
        }
        let mut value = TokenStream::new();
        let mut in_bars = false;
        while let Some(t) = p.next() {
            if is_punct(Some(&t), ',') && !in_bars {
                break;
            }
            if is_punct(Some(&t), '|') && (value.is_empty() || in_bars || value.to_string() == "move") {
                in_bars = !in_bars;
            }
            value.extend([t]);
        }
        out.push(Arg { label, value });
    }
    out
}

/// Where text is shown, and so translated.
const TEXT: &str = "LocalizedStringResource";

/// The type `.name` stands for, given the callee and the argument's label.
fn dot_type(callee: &str, label: &str) -> Option<&'static str> {
    Some(match (callee, label) {
        (_, "placement") => "ToolbarItemPlacement",
        ("ToolbarSpacer", _) => "SpacerSizing",
        ("tab_bar_minimize_behavior", _) => "TabBarMinimizeBehavior",
        ("Text" | "Button" | "Toggle" | "Stepper" | "TextField" | "SecureField" | "Section" | "Label" | "NavigationLink" | "Menu" | "Tab", "") => TEXT,
        ("navigation_title" | "tab_item" | "alert" | "confirmation_dialog" | TEXT, "") | ("alert", "message") | ("searchable", "prompt") | (_, "footer") => {
            TEXT
        }
        ("Image", "") => "ImageResource",
        ("Color", "") => "Color",
        ("VStack", "alignment") => "HorizontalAlignment",
        ("HStack", "alignment") => "VerticalAlignment",
        (_, "alignment" | "anchor" | "start_point" | "end_point") => "Alignment",
        (_, "color" | "colors") => "Color",
        (_, "edges") | ("padding", _) => "Edge",
        (_, "content_mode") | ("aspect_ratio", _) => "ContentMode",
        ("frame", _) | (_, "width" | "height") => "f64",
        (_, "weight") | ("font_weight" | "weight", _) => "FontWeight",
        ("font", _) => "Font",
        ("glass_effect" | "background", "in") => "GlassOutline",
        ("foreground_style" | "tint" | "fill" | "stroke" | "border" | "background" | "overlay", _) => "Color",
        ("multiline_text_alignment", _) => "TextAlignment",
        ("button_style", _) => "ButtonStyle",
        ("glass_effect", _) => "Glass",
        ("control_size", _) => "ControlSize",
        ("picker_style", _) => "PickerStyle",
        ("transition" | "combined", _) => "Transition",
        ("animation" | "with_animation", _) => "Animation",
        ("ScrollView", _) | (_, "axis") => "Axis",
        ("keyboard_type", _) => "KeyboardType",
        ("submit_label", _) => "SubmitLabel",
        ("text_content_type", _) => "TextContentType",
        ("text_input_autocapitalization", _) => "TextInputAutocapitalization",
        ("text_field_style", _) => "TextFieldStyle",
        ("scroll_dismisses_keyboard", _) => "ScrollDismissesKeyboardMode",
        ("color_scheme" | "preferred_color_scheme", _) => "ColorScheme",
        ("navigation_bar_title_display_mode", _) => "TitleDisplayMode",
        ("presentation_detents", _) => "PresentationDetent",
        ("rotation_effect", _) => "Angle",
        _ => return None,
    })
}

/// Labels that are set with a method after construction.
fn is_setter(callee: &str, label: &str) -> bool {
    matches!(label, "alignment" | "spacing" | "min_length" | "shows_indicators" | "step" | "footer" | "placement" | "axis")
        || (callee == "TabView" && label == "selection")
}

fn constructor(name: &str, path: TokenStream, args: Vec<Arg>, trailing: Option<Group>, label: Option<Group>) -> Result<TokenStream> {
    let mut positional = Vec::new();
    let mut setters = TokenStream::new();
    let mut keyed = false;
    let mut horizontal = None;
    for a in &args {
        let l = a.name();
        if name == "Image" && l == "system_name" {
            let v = a.value(name, "")?;
            return Ok(quote!(#path::system(#v)));
        }
        if name == "Tab" && l == "role" {
            positional.extend([quote!("Search"), quote!("magnifyingglass")]);
            setters.extend(quote!(.searches()));
        } else if name == "Button" && l == "role" {
            let role = a.value.to_string();
            if role.contains("destructive") {
                setters.extend(quote!(.destructive()));
            }
        } else if name == "ScrollView" && l.is_empty() {
            horizontal = Some(a.value(name, "")?);
        } else if is_setter(name, &l) {
            let (f, v) = (format_ident!("{}", l), a.value(name, "")?);
            setters.extend(quote!(.#f(#v)));
        } else {
            keyed |= name == "ForEach" && l == "id";
            positional.push(a.value(name, "")?);
        }
    }
    if let Some(axis) = horizontal {
        setters.extend(quote!(.axis(#axis)));
    }
    if name == "ProgressView" {
        let v = positional.first().map_or(quote!(::core::option::Option::None), |v| quote!(::core::option::Option::Some(#v)));
        return Ok(quote!(#path(#v)));
    }
    let body = trailing.map(|g| g.stream());
    if name == "Button" && positional.len() == 2 {
        // A title and a system image.
        let (title, icon) = (positional.remove(0), positional.remove(0));
        positional.push(quote!(::rustui::views_api::Label(#title, #icon)));
    }
    match (name, body) {
        ("Menu", Some(body)) => {
            if let Some(l) = label {
                positional.insert(0, views(l.stream())?);
            }
            if positional.len() == 2 {
                let (title, icon) = (positional.remove(0), positional.remove(0));
                positional.push(quote!(::rustui::views_api::Label(#title, #icon)));
            }
            let content = views(body)?;
            Ok(quote!(#path(#(#positional,)* #content)#setters))
        }
        ("Button", Some(body)) => {
            if let Some(l) = label {
                positional.insert(0, views(l.stream())?);
            }
            let f = action(body, "")?;
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("NavigationLink", Some(body)) => {
            if let Some(l) = label {
                positional.insert(0, views(l.stream())?);
            }
            let f = view_closure(body)?;
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("ForEach" | "GeometryReader", Some(body)) => {
            let f = view_closure(body)?;
            let path = if keyed { quote!(::rustui::views_api::ForEachBy) } else { path };
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("Toggle", Some(body)) => {
            let l = views(body)?;
            Ok(quote!(#path(#l, #(#positional),*)#setters))
        }
        ("Section", Some(body)) => {
            let content = views(body)?;
            let header = positional.pop().unwrap_or_else(|| quote!(()));
            Ok(quote!(#path(#header, #content)#setters))
        }
        (_, Some(body)) => {
            let content = views(body)?;
            Ok(quote!(#path(#(#positional,)* #content)#setters))
        }
        (_, None) => Ok(quote!(#path(#(#positional),*)#setters)),
    }
}

/// Modifiers after a view: `.name(args) { trailing }`.
fn postfix(p: &mut Parser, mut out: TokenStream) -> Result<TokenStream> {
    while is_punct(p.peek(), '.') && !is_punct(p.look(1), '.') {
        let dot = p.next();
        let Some(name) = ident(p.peek()).cloned() else {
            // A tuple index.
            out.extend(dot);
            out.extend(p.next());
            continue;
        };
        p.at += 1;
        let args = p.group(Delimiter::Parenthesis);
        let trailing = p.group(Delimiter::Brace);
        if args.is_none() && trailing.is_none() {
            out = quote!(#out.#name);
            continue;
        }
        let args = args.map(|g| arguments(g.stream())).unwrap_or_default();
        // `{ actions } message: { text }`.
        let message = match (p.word("message"), p.look(2)) {
            (true, Some(T::Group(g))) if trailing.is_some() && is_punct(p.look(1), ':') && g.delimiter() == Delimiter::Brace => {
                p.at += 2;
                p.group(Delimiter::Brace)
            }
            _ => None,
        };
        out = modifier(out, &renamed(&name), args, trailing, message)?;
    }
    Ok(out)
}

fn modifier(out: TokenStream, f: &Ident, args: Vec<Arg>, trailing: Option<Group>, message: Option<Group>) -> Result<TokenStream> {
    let name = f.to_string();
    let body = trailing.map(|g| g.stream());
    let values = || args.iter().map(|a| a.value(&name, "")).collect::<Result<Vec<_>>>();
    let labeled = args.iter().any(|a| a.label.is_some());
    Ok(match name.as_str() {
        "frame" | "shadow" if labeled => {
            let ty = if name == "frame" { quote!(Frame) } else { quote!(Shadow) };
            let mut spec = quote!(#ty::new());
            for a in &args {
                let (l, v) = (format_ident!("{}", a.name()), a.value(&name, "")?);
                spec.extend(quote!(.#l(#v)));
            }
            quote!(#out.#f(#spec))
        }
        "padding" => {
            let v = values()?;
            match &v[..] {
                [] => quote!(#out.#f(())),
                [one] => quote!(#out.#f(#one)),
                many => quote!(#out.#f((#(#many),*))),
            }
        }
        "alert" | "confirmation_dialog" if body.is_some() => {
            let shown = args.iter().filter(|a| !a.label("title_visibility")).map(|a| a.value(&name, "")).collect::<Result<Vec<_>>>()?;
            let actions = views(body.unwrap_or_default())?;
            let message = views(message.map(|g| g.stream()).unwrap_or_default())?;
            let f = if name == "alert" { format_ident!("alert_with") } else { f.clone() };
            quote!(#out.#f(#(#shown,)* #actions, #message))
        }
        "glass_effect" => {
            let pick = |outline: bool| args.iter().find(|a| a.label("in") == outline).map(|a| a.value(&name, "")).transpose();
            let glass = pick(false)?.unwrap_or(quote!(Glass::REGULAR));
            let outline = pick(true)?.unwrap_or(quote!(GlassOutline::CAPSULE));
            quote!(#out.#f(#glass, #outline))
        }
        "background" if args.iter().any(|a| a.label("in")) => {
            let pick = |shape: bool| args.iter().find(|a| a.label("in") == shape).map(|a| a.value(&name, if shape { "in" } else { "" })).transpose();
            let (Some(fill), Some(shape)) = (pick(false)?, pick(true)?) else {
                return Err(Error::new(f.span(), "`.background(in:)` needs a colour and a shape"));
            };
            quote!(#out.#f(::rustui::views_api::Shape::fill(#shape, #fill)))
        }
        "background" | "overlay" => {
            let content = match body {
                Some(b) => views(b)?,
                None => args.iter().find(|a| a.label.is_none()).map_or(Ok(quote!(())), |a| a.value(&name, "content"))?,
            };
            match args.iter().find(|a| a.label("alignment")) {
                Some(a) => {
                    let (aligned, v) = (format_ident!("{}_aligned", name), a.value(&name, "")?);
                    quote!(#out.#aligned(#v, #content))
                }
                None => quote!(#out.#f(#content)),
            }
        }
        "offset" if labeled => {
            let pick = |l: &str| args.iter().find(|a| a.label(l)).map_or(Ok(quote!(0.0)), |a| a.value(&name, ""));
            let (x, y) = (pick("x")?, pick("y")?);
            quote!(#out.#f(#x, #y))
        }
        "fixed_size" if labeled => {
            let v = values()?;
            quote!(#out.fixed_size_axes(#(#v),*))
        }
        "autocorrection_disabled" if args.is_empty() => quote!(#out.#f(true)),
        "focused" if args.iter().any(|a| a.label("equals")) => {
            let v = values()?;
            quote!(#out.focused_equals(#(#v),*))
        }
        "ignores_safe_area" if !args.is_empty() => {
            let v = args.last().expect("not empty").value(&name, "edges")?;
            quote!(#out.ignores_safe_area_edges(#v))
        }
        "aspect_ratio" if args.len() == 1 && labeled => {
            let fill = args[0].value.to_string().contains("fill");
            if fill { quote!(#out.scaled_to_fill()) } else { quote!(#out.scaled_to_fit()) }
        }
        "tab_view_bottom_accessory" if !args.is_empty() => {
            let (enabled, accessory) = (args[0].value(&name, "")?, views(body.unwrap_or_default())?);
            quote!(#out.tab_view_bottom_accessory_if(#enabled, #accessory))
        }
        "searchable" => {
            let pick = |l: &str| args.iter().find(|a| a.label(l)).map(|a| a.value(&name, "")).transpose();
            let text = pick("text")?.ok_or_else(|| Error::new(f.span(), "`.searchable` needs `text: $text`"))?;
            let prompt = pick("prompt")?.unwrap_or(quote!("Search"));
            quote!(#out.#f(#text, #prompt))
        }
        "on_tap_gesture" if args.iter().any(|a| a.label("count")) => {
            let double = args[0].value.to_string() == "2";
            let run = action(body.unwrap_or_default(), "")?;
            if double { quote!(#out.on_double_tap_gesture(#run)) } else { quote!(#out.on_tap_gesture(#run)) }
        }
        "environment" if args.len() == 2 => {
            let v = values()?;
            quote!(#out.environment_value(#(#v),*))
        }
        "visual_effect" if body.is_some() => {
            let effect = view_closure(body.unwrap_or_default())?;
            quote!(#out.#f(#effect))
        }
        // `.task { .. }` and `.task(id: value) { .. }`
        "task" if body.is_some() => {
            let body = rust(body.unwrap_or_default())?;
            let work = closure(quote!(||), quote!(async move { #body; }));
            match values()?.first() {
                Some(id) => quote!(#out.task_id(#id, #work)),
                None => quote!(#out.task(#work)),
            }
        }
        _ => {
            let v = values()?;
            let extra = match (body, name.as_str()) {
                (None, _) => None,
                (Some(b), "on_change") => Some(action(b, "_, _")?),
                (Some(b), n) if n.starts_with("on_") => Some(action(b, "")?),
                (Some(b), "sheet") => Some(view_closure(b)?),
                (Some(b), _) => Some(views(b)?),
            };
            quote!(#out.#f(#(#v,)* #extra))
        }
    })
}

// Closures

/// Splits `|a, b| body` or Swift's `a, b in body`.
fn parameters(ts: TokenStream) -> (Option<TokenStream>, TokenStream) {
    let tokens: Vec<T> = ts.clone().into_iter().collect();
    if is_punct(tokens.first(), '|') {
        let Some(end) = tokens[1..].iter().position(|t| is_punct(Some(t), '|')) else { return (None, ts) };
        let end = end + 1;
        return (Some(tokens[1..end].iter().cloned().collect()), tokens[end + 1..].iter().cloned().collect());
    }
    let head = tokens.iter().take_while(|t| matches!(t, T::Ident(i) if i != "in") || is_punct(Some(t), ',')).count();
    if head > 0 && matches!(tokens.get(head), Some(T::Ident(i)) if i == "in") {
        return (Some(tokens[..head].iter().cloned().collect()), tokens[head + 1..].iter().cloned().collect());
    }
    (None, ts)
}

fn action(body: TokenStream, default_parameters: &str) -> Result<TokenStream> {
    let (params, body) = parameters(body);
    let params = match params {
        Some(p) => p,
        None => default_parameters.parse().expect("the defaults are valid"),
    };
    let body = rust(body)?;
    Ok(closure(quote!(|#params|), quote!({ #body; })))
}

fn view_closure(body: TokenStream) -> Result<TokenStream> {
    let (params, body) = parameters(body);
    let body = views(body)?;
    Ok(closure(quote!(|#params|), body))
}

/// A `move` closure with its own copies of the fields of `self` it mentions, so
/// several closures can use the same field and each can run more than once.
fn closure(bars: TokenStream, body: TokenStream) -> TokenStream {
    let mut fields = BTreeSet::new();
    let body = capture(body, &mut fields);
    if fields.is_empty() {
        return quote!(move #bars #body);
    }
    let names: Vec<Ident> = fields.iter().map(|f| Ident::new(f, Span::call_site())).collect();
    let locals: Vec<Ident> = names.iter().map(local).collect();
    quote!({
        #(let #locals = ::core::clone::Clone::clone(&self.#names);)*
        #[allow(unused_variables)]
        move #bars {
            #(let #locals = ::core::clone::Clone::clone(&#locals);)*
            #body
        }
    })
}
fn local(field: &Ident) -> Ident {
    format_ident!("__self_{}", field, span = field.span())
}

fn capture(ts: TokenStream, fields: &mut BTreeSet<String>) -> TokenStream {
    let tokens: Vec<T> = ts.into_iter().collect();
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let is_field = matches!(&tokens[i], T::Ident(s) if s == "self")
            && is_punct(tokens.get(i + 1), '.')
            && ident(tokens.get(i + 2)).is_some()
            && !matches!(tokens.get(i + 3), Some(T::Group(g)) if g.delimiter() == Delimiter::Parenthesis);
        if is_field && let Some(name) = ident(tokens.get(i + 2)) {
            fields.insert(name.to_string());
            out.push(T::Ident(local(name)));
            i += 3;
            continue;
        }
        out.push(match &tokens[i] {
            T::Group(g) => regroup(g, capture(g.stream(), fields)),
            t => t.clone(),
        });
        i += 1;
    }
    out.into_iter().collect()
}
fn regroup(g: &Group, inner: TokenStream) -> T {
    let mut new = Group::new(g.delimiter(), inner);
    new.set_span(g.span());
    T::Group(new)
}

// Expressions

/// An argument: a view, a literal to interpolate, a `.name`, or plain Rust.
fn argument(ts: TokenStream, dot: Option<&'static str>) -> Result<TokenStream> {
    let tokens: Vec<T> = ts.clone().into_iter().collect();
    match (tokens.first(), tokens.get(1)) {
        (Some(T::Punct(p)), Some(T::Ident(name))) if p.as_char() == '.' => {
            let Some(ty) = dot else {
                return Err(Error::new(
                    p.span(),
                    format!("cannot tell which type `.{name}` belongs to here; write it in full, such as `Type::{}`", snake(&name.to_string()).to_uppercase()),
                ));
            };
            let ty = Ident::new(ty, name.span());
            let mut p = Parser { tokens: tokens.clone(), at: 2 };
            let args = p.group(Delimiter::Parenthesis);
            let head = member(ty.to_token_stream(), name, args)?;
            let mut rest = Parser::new(p.tokens[p.at.min(p.tokens.len())..].iter().cloned().collect());
            let value = postfix(&mut rest, head)?;
            let tail = rust(rest.tokens[rest.at.min(rest.tokens.len())..].iter().cloned().collect())?;
            Ok(quote!(#value #tail))
        }
        (Some(T::Literal(l)), _) => {
            let head = interpolate(l, dot == Some(TEXT) && tokens.len() == 1)?;
            let tail = rust(tokens[1..].iter().cloned().collect())?;
            Ok(quote!(#head #tail))
        }
        // `[.blue, .red]`
        (Some(T::Group(g)), None) if g.delimiter() == Delimiter::Bracket => {
            let items = arguments(g.stream()).into_iter().map(|a| argument(a.value, dot)).collect::<Result<Vec<_>>>()?;
            Ok(quote!([#(#items),*]))
        }
        // `if x { .blue } else { .red }`
        (Some(T::Ident(i)), _) if i == "if" => branches(tokens, dot),
        (Some(T::Ident(i)), Some(T::Group(_))) if is_type_name(i) && !is_rust_constructor(i) => {
            let mut p = Parser { tokens, at: 0 };
            let v = view(&mut p)?;
            if p.done() { Ok(v) } else { rust(ts) }
        }
        _ => rust(ts),
    }
}

fn is_rust_constructor(i: &Ident) -> bool {
    ["Some", "None", "Ok", "Err", "Box", "Rc", "Arc", "Vec", "String"].contains(&i.to_string().as_str())
}

fn branches(tokens: Vec<T>, dot: Option<&'static str>) -> Result<TokenStream> {
    let mut out = TokenStream::new();
    let mut condition = TokenStream::new();
    for t in tokens {
        match t {
            T::Group(g) if g.delimiter() == Delimiter::Brace => {
                out.extend(rust(std::mem::take(&mut condition))?);
                let inner = argument(g.stream(), dot)?;
                out.extend([regroup(&g, inner)]);
            }
            t => condition.extend([t]),
        }
    }
    out.extend(condition);
    Ok(out)
}

/// `"{a} of {b.c}"` as a `format!`, or as text to translate, whose key is then
/// `{} of {}`. Literals without braces stay as they are.
fn interpolate(l: &Literal, translate: bool) -> Result<TokenStream> {
    let Ok(s) = syn::parse2::<syn::LitStr>(l.to_token_stream()) else { return Ok(l.to_token_stream()) };
    let text = s.value();
    if !text.contains(['{', '}']) {
        return Ok(l.to_token_stream());
    }
    let (mut format, mut key) = (String::new(), String::new());
    let (mut specs, mut values) = (Vec::new(), Vec::new());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' if chars.peek() == Some(&c) => {
                chars.next();
                format.extend([c, c]);
                key.extend([c, c]);
            }
            '{' => {
                let (mut code, mut depth) = (String::new(), 0);
                loop {
                    match chars.next() {
                        Some('}') if depth == 0 => break,
                        Some(c) => {
                            depth += i32::from(c == '{') - i32::from(c == '}');
                            code.push(c);
                        }
                        None => return Err(Error::new(l.span(), "this `{` is never closed; write `{{` for a brace")),
                    }
                }
                let (code, spec) = split_spec(&code);
                let value: TokenStream = code.parse().map_err(|_| Error::new(l.span(), format!("`{code}` is not an expression")))?;
                if value.is_empty() {
                    return Err(Error::new(l.span(), "put a value between the braces"));
                }
                values.push(rust(respan(value, l.span()))?);
                specs.push(format!("{{{spec}}}"));
                format.push_str(&format!("{{{spec}}}"));
                key.push_str("{}");
            }
            c => {
                format.push(c);
                key.push(c);
            }
        }
    }
    if translate && values.is_empty() {
        return Ok(syn::LitStr::new(&key.replace("{{", "{").replace("}}", "}"), l.span()).to_token_stream());
    }
    if translate {
        let key = syn::LitStr::new(&key, l.span());
        return Ok(quote!(::rustui::resource::LocalizedStringResource::interpolated(#key, ::std::vec![#(::std::format!(#specs, #values)),*])));
    }
    let format = syn::LitStr::new(&format, l.span());
    Ok(quote!(::std::format!(#format #(, #values)*)))
}
/// Separates `:.2` from the expression before it, ignoring `::`.
fn split_spec(code: &str) -> (&str, &str) {
    let b = code.as_bytes();
    let at = (0..b.len()).rev().find(|&i| b[i] == b':' && b.get(i + 1) != Some(&b':') && (i == 0 || b[i - 1] != b':'));
    match at {
        Some(i) => code.split_at(i),
        None => (code, ""),
    }
}
fn respan(ts: TokenStream, span: Span) -> TokenStream {
    ts.into_iter()
        .map(|t| match t {
            T::Group(g) => {
                let mut new = Group::new(g.delimiter(), respan(g.stream(), span));
                new.set_span(span);
                T::Group(new)
            }
            mut t => {
                t.set_span(span);
                t
            }
        })
        .collect()
}

/// Rust code with the few Swift conveniences: `$name`, assignment to state,
/// `withAnimation` and `Color.blue`.
fn rust(ts: TokenStream) -> Result<TokenStream> {
    let mut p = Parser::new(ts);
    let mut out = TokenStream::new();
    while let Some(t) = p.next() {
        match &t {
            T::Punct(d) if d.as_char() == '$' && ident(p.peek()).is_some() => {
                if p.word("self") {
                    p.at += 2;
                }
                let Some(name) = ident(p.peek()).cloned() else { return Err(Error::new(d.span(), "expected a name after `$`")) };
                p.at += 1;
                // `$user.name` leads to a field, `$name.animation()` calls a method.
                let mut path = Vec::new();
                while is_punct(p.peek(), '.')
                    && let Some(field) = ident(p.look(1)).cloned()
                    && !matches!(p.look(2), Some(T::Group(g)) if g.delimiter() == Delimiter::Parenthesis)
                {
                    path.push(field);
                    p.at += 2;
                }
                let binding = match &path[..] {
                    [] => quote!(self.#name.binding()),
                    _ => quote!(self.#name.__field(|v| &v #(.#path)*, |v| &mut v #(.#path)*)),
                };
                out.extend(postfix(&mut p, binding)?);
            }
            T::Ident(i) if i == "self" && is_punct(p.peek(), '.') => match assignment(&mut p, i)? {
                Some(ts) => out.extend(ts),
                None => out.extend([t]),
            },
            T::Ident(i) if i == "withAnimation" || i == "with_animation" => {
                let args = p.group(Delimiter::Parenthesis).map(|g| arguments(g.stream())).unwrap_or_default();
                let mut args = args.iter().map(|a| a.value("with_animation", "")).collect::<Result<Vec<_>>>()?;
                if args.is_empty() {
                    args.push(quote!(Animation::DEFAULT));
                }
                let f = Ident::new("with_animation", i.span());
                match p.group(Delimiter::Brace) {
                    Some(b) => {
                        let body = rust(b.stream())?;
                        out.extend(quote!(#f(#(#args),*, || { #body })));
                    }
                    None => out.extend(quote!(#f(#(#args),*))),
                }
            }
            T::Ident(i) if is_punct(p.peek(), '.') => match static_member(i, &mut p)? {
                Some(ts) => out.extend(ts),
                None => out.extend([t]),
            },
            T::Group(g) => {
                let inner = rust(g.stream())?;
                out.extend([regroup(g, inner)]);
            }
            _ => out.extend([t]),
        }
    }
    Ok(out)
}

/// `self.name = value` and `self.model.name += value`, after `self`.
fn assignment(p: &mut Parser, this: &Ident) -> Result<Option<TokenStream>> {
    let mut path = Vec::new();
    while is_punct(p.look(2 * path.len()), '.')
        && let Some(name) = ident(p.look(2 * path.len() + 1)).cloned()
    {
        path.push(name);
    }
    let end = 2 * path.len();
    if path.is_empty() {
        return Ok(None);
    }
    let operator = match (p.look(end), p.look(end + 1)) {
        (Some(T::Punct(a)), next) if a.as_char() == '=' && !(a.spacing() == Spacing::Joint && (is_punct(next, '=') || is_punct(next, '>'))) => None,
        (Some(T::Punct(a)), Some(T::Punct(b))) if "+-*/".contains(a.as_char()) && a.spacing() == Spacing::Joint && b.as_char() == '=' => {
            Some([a.clone(), Punct::new('=', Spacing::Alone)])
        }
        _ => return Ok(None),
    };
    p.at += end + if operator.is_some() { 2 } else { 1 };
    let mut value = TokenStream::new();
    while let Some(t) = p.peek() {
        if is_punct(Some(t), ';') || is_punct(Some(t), ',') {
            break;
        }
        value.extend(p.next());
    }
    let value = rust(value)?;
    Ok(Some(match operator {
        None => quote!(#this #(.#path)*.set(#value)),
        Some([a, b]) => quote!({
            let value = #value;
            #this #(.#path)*.update(move |target| *target #a #b value)
        }),
    }))
}
