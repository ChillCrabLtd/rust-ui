//! Translates SwiftUI-like syntax to plain rustui calls, token by token.

use crate::check;
use proc_macro2::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree as T};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use syn::{Error, Result};

pub fn expand(input: TokenStream) -> TokenStream {
    let views = views(input).unwrap_or_else(check::wrong);
    let mistakes = check::reported();
    quote!({ #mistakes #views })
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
    /// Skips what is left of a view that started at `from`.
    fn recover(&mut self, from: usize) {
        self.at = self.at.max(from + 1);
        while let Some(t) = self.peek() {
            let starts = ident(Some(t)).is_some_and(|i| is_type_name(i) || ["if", "for", "match", "let"].iter().any(|w| i == w));
            if starts || is_punct(Some(t), ';') || is_punct(Some(t), ',') {
                break;
            }
            self.at += 1;
        }
    }
    /// Everything up to the next brace group.
    fn until_brace(&mut self) -> TokenStream {
        let mut out = TokenStream::new();
        let missing = check::missing_brace(&self.tokens[self.at..]).map(|i| self.at + i);
        while Some(self.at) != missing
            && let Some(t) = self.peek()
        {
            if matches!(t, T::Group(g) if g.delimiter() == Delimiter::Brace) {
                break;
            }
            out.extend(self.next());
        }
        out
    }
}

pub fn is_punct(t: Option<&T>, c: char) -> bool {
    matches!(t, Some(T::Punct(p)) if p.as_char() == c)
}
pub fn ident(t: Option<&T>) -> Option<&Ident> {
    if let Some(T::Ident(i)) = t { Some(i) } else { None }
}
fn is_type_name(i: &Ident) -> bool {
    i.to_string().starts_with(|c: char| c.is_ascii_uppercase())
}

/// `camelCase` to `snake_case`; names already in Rust style are unchanged.
pub fn snake(name: &str) -> String {
    // Abbreviations do not follow the rule.
    match name {
        "rotation3DEffect" => return "rotation_3d_effect".into(),
        "glassEffectID" => return "glass_effect_id".into(),
        "onOpenURL" => return "on_open_url".into(),
        "callJavaScript" => return "call_javascript".into(),
        "loadHTML" => return "load_html".into(),
        "sourceID" => return "source_id".into(),
        _ => {}
    }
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
    if check::is_completed(i) {
        return i.clone();
    }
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
    sequence(ts, item)
}
fn sequence(ts: TokenStream, item: fn(&mut Parser) -> Result<TokenStream>) -> Result<TokenStream> {
    let mut p = Parser::new(ts);
    let before = BOUND.with_borrow(Vec::len);
    let mut lets = TokenStream::new();
    let mut items = Vec::new();
    while !p.done() {
        if is_punct(p.peek(), ';') || is_punct(p.peek(), ',') {
            p.at += 1;
        } else if p.word("let") {
            let statement = statement(&mut p);
            let pattern = statement.clone().into_iter().skip(1).take_while(|t| !is_punct(Some(t), '=')).collect();
            lets.extend(rust(statement)?);
            bind(&pattern);
        } else {
            let from = p.at;
            items.push(item(&mut p).unwrap_or_else(|e| {
                p.recover(from);
                check::wrong(e)
            }));
        }
    }
    BOUND.with_borrow_mut(|b| b.truncate(before));
    let combined = combine(items);
    Ok(if lets.is_empty() { combined } else { quote!({ #lets #combined }) })
}

/// A `let` with its semicolon, which is put there if it is missing.
fn statement(p: &mut Parser) -> TokenStream {
    let (start, mut out) = (p.span(), TokenStream::new());
    while let Some(t) = p.peek().cloned() {
        // The next line starts with a view.
        let is_view = ident(Some(&t)).is_some_and(is_type_name) && matches!(p.look(1), Some(T::Group(_)));
        if is_view && !matches!(&p.tokens[p.at - 1], T::Punct(_)) && check::line(t.span()) != check::line(p.tokens[p.at - 1].span()) {
            break;
        }
        p.at += 1;
        let end = is_punct(Some(&t), ';');
        out.extend([t]);
        if end {
            return out;
        }
    }
    check::report(start, "this `let` needs a `;` at its end");
    out.extend([T::Punct(Punct::new(';', Spacing::Alone))]);
    out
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

/// A view among others. If it may be something else, that is checked by itself:
/// what is around it would not be a view either, and Rust would say that too.
fn item(p: &mut Parser) -> Result<TokenStream> {
    let known = ident(p.peek()).is_some_and(|i| check::is_known(&i.to_string()) || ["if", "match", "for"].iter().any(|w| i == w));
    let span = p.span();
    let view = view(p)?;
    Ok(if known { view } else { quote_spanned!(span=> ::rustui::view::given(#view)) })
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
        // Plain loops have nothing but the position to identify items by.
        let content = binding(&pattern, || block(p, "for"))?;
        let f = closure(quote!(|(_, #pattern)|), content);
        return Ok(quote!(::rustui::views::ForEachBy(::core::iter::Iterator::enumerate(::core::iter::IntoIterator::into_iter(#items)), |(i, _)| *i, #f)));
    }
    if let Some(g) = p.group(Delimiter::Brace) {
        let inner = g.stream();
        let start = quote!({ #inner });
        return postfix(p, start);
    }
    let start = primary(p)?;
    let mut out = postfix(p, start)?;
    // `Text("a") + Text("b")`.
    while is_punct(p.peek(), '+') {
        p.at += 1;
        let next = primary(p)?;
        let next = postfix(p, next)?;
        out = quote!(#out + #next);
    }
    Ok(out)
}

fn brace(p: &mut Parser, what: &str) -> Result<Group> {
    let span = p.span();
    p.group(Delimiter::Brace).ok_or_else(|| Error::new(span, format!("expected {what} in braces")))
}

/// The views in braces after `if` and the like.
fn block(p: &mut Parser, what: &str) -> Result<TokenStream> {
    if let Some(g) = p.group(Delimiter::Brace) {
        return views(g.stream());
    }
    check::report(p.span(), format!("the views of `{what}` go in braces: `{what} .. {{ .. }}`"));
    if p.done() { Ok(quote!(())) } else { item(p) }
}

fn conditional(p: &mut Parser) -> Result<TokenStream> {
    p.at += 1;
    let condition = rust(p.until_brace())?;
    let yes = binding(&bound_by_condition(&condition), || block(p, "if"))?;
    if !p.word("else") {
        return Ok(quote!(if #condition { ::core::option::Option::Some(#yes) } else { ::core::option::Option::None }));
    }
    p.at += 1;
    let no = if p.word("if") { conditional(p)? } else { block(p, "else")? };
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
        let value = binding(&pattern, || match q.group(Delimiter::Brace) {
            Some(g) => views(g.stream()),
            None => item(&mut q),
        })?;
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
    // `(Text("a") + Text("b")).bold()`.
    if let Some(g) = p.group(Delimiter::Parenthesis) {
        let mut inside = Parser::new(g.stream());
        if inside.done() {
            return Err(Error::new(g.span(), "expected a view in these parentheses"));
        }
        let view = view(&mut inside)?;
        if !inside.done() {
            return Err(Error::new(inside.span(), "only one view goes in parentheses; `Group { .. }` takes several"));
        }
        return Ok(quote_spanned!(g.span()=> (#view)));
    }
    let Some(first) = ident(p.peek()).cloned() else {
        return Err(match p.peek() {
            Some(T::Literal(l)) if l.to_string().starts_with('"') => Error::new(span, format!("text is shown with a view: `Text({l})`")),
            Some(T::Literal(l)) => Error::new(span, format!("this is not a view; `Text(\"{l}\")` shows it")),
            Some(T::Punct(d)) if d.as_char() == '.' => Error::new(span, "a modifier needs a view before it"),
            _ => Error::new(span, "expected a view"),
        });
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
    // `layout { .. }`, where `layout` is an `AnyLayout`.
    if args.is_none()
        && !is_type_name(&last)
        && last != "self"
        && let Some(content) = p.group(Delimiter::Brace)
    {
        let content = views(content.stream())?;
        return Ok(quote!(#path.clone().content(#content)));
    }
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
    let trailing = p.group(Delimiter::Brace);
    // `{ .. } label: { .. } footer: { .. }`.
    let mut blocks = Vec::new();
    while trailing.is_some()
        && let (Some(name), true, Some(T::Group(g))) = (ident(p.peek()).cloned(), is_punct(p.look(1), ':'), p.look(2).cloned())
        && g.delimiter() == Delimiter::Brace
    {
        p.at += 3;
        blocks.push((snake(&name.to_string()), g.stream()));
    }
    let name = last.to_string();
    if trailing.is_none() && check::needs_braces(&name) {
        return Err(Error::new(last.span(), format!("the views of `{name}` go in braces: `{name} {{ .. }}`")));
    }
    if args.is_none() && trailing.is_none() {
        return Ok(path);
    }
    let args = match &args {
        Some(g) => check::arguments(&name, arguments(g.stream())),
        None => Vec::new(),
    };
    let path = if simple { quote!(#first) } else { path };
    if !check::is_known(&name) {
        return own_view(path, args, trailing.map(|g| g.stream()), blocks);
    }
    constructor(&name, path, args, trailing.map(|g| g.stream()), blocks)
}

/// Says that the parentheses of the last call are those in the code, where
/// editors look for them.
fn in_place(call: TokenStream, parentheses: Option<Span>) -> TokenStream {
    let mut tokens: Vec<T> = call.into_iter().collect();
    if let (Some(T::Group(g)), Some(span)) = (tokens.last_mut(), parentheses) {
        g.set_span(span);
    }
    tokens.into_iter().collect()
}

/// A view of the app. Its labels are the names of its fields, in their order.
fn own_view(path: TokenStream, args: Vec<Arg>, body: Option<TokenStream>, blocks: Vec<(String, TokenStream)>) -> Result<TokenStream> {
    let labels: Vec<TokenStream> = args
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let l = a.label.as_ref()?;
            let (l, is_at) = (renamed(l), Ident::new("is_at", l.span()));
            let place = Literal::usize_suffixed(i);
            Some(quote_spanned!(l.span()=> labels.#l.#is_at::<#place>();))
        })
        .collect();
    let args = args.into_iter().map(|a| Arg { label: None, ..a }).collect();
    let span = path.clone().into_iter().last().map_or(Span::call_site(), |t| t.span());
    let view = constructor("", path, args, body, blocks)?.into_iter().map(|t| match t {
        T::Group(mut g) => {
            g.set_span(span);
            T::Group(g)
        }
        t => t,
    });
    let view: TokenStream = view.collect();
    Ok(if labels.is_empty() { view } else { quote!(::rustui::view::labelled(#view, |labels| { #(#labels)* })) })
}

/// `Color.blue` and `Font.system(..)`, written with a dot as in Swift.
fn static_member(ty: &Ident, p: &mut Parser) -> Result<Option<TokenStream>> {
    const TYPES: &[&str] = &[
        "Date",
        "EditMode",
        "HorizontalAlignment",
        "VerticalAlignment",
        "PresentationDetent",
        "Color",
        "Font",
        "Animation",
        "Edge",
        "Alignment",
        "FontWeight",
        "FontDesign",
        "FontWidth",
        "CachePolicy",
        "Axis",
        "Transition",
        "ImageResource",
        "LocalizedStringResource",
    ];
    if !TYPES.contains(&ty.to_string().as_str()) || !is_punct(p.peek(), '.') {
        return Ok(None);
    }
    let Some(name) = ident(p.look(1)).cloned() else { return Ok(None) };
    p.at += 2;
    let value = member(ty.to_token_stream(), &name, p.group(Delimiter::Parenthesis))?;
    Ok(Some(if ty == "Color" { lighter(p, value) } else { value }))
}
/// `.blue.gradient`, which is a property in Swift.
fn lighter(p: &mut Parser, color: TokenStream) -> TokenStream {
    let is_gradient = is_punct(p.peek(), '.') && ident(p.look(1)).is_some_and(|i| i == "gradient") && !matches!(p.look(2), Some(T::Group(_)));
    if !is_gradient {
        return color;
    }
    p.at += 2;
    quote!(#color.gradient())
}

/// `Type::NAME` or `Type::name(args)`.
fn member(ty: TokenStream, name: &Ident, args: Option<Group>) -> Result<TokenStream> {
    let args = args.map(|g| check::arguments(&format!("{ty}.{name}"), arguments(g.stream()))).unwrap_or_default();
    if args.is_empty() {
        // `.blue`, or `.BLUE` as an editor may complete it.
        let is_constant = check::is_completed(name) || !name.to_string().contains(|c: char| c.is_ascii_lowercase());
        let c = if is_constant { name.clone() } else { Ident::new(&snake(&name.to_string()).to_uppercase(), name.span()) };
        return Ok(quote!(#ty::#c));
    }
    let f = renamed(name);
    if let Some(ts) = named_by_labels(&ty, &f, &args)? {
        return Ok(ts);
    }
    // `Font.system(size:weight:design:)` has no direct counterpart.
    let is_look = |a: &Arg| f == "system" && (a.label("weight") || a.label("design"));
    let (rest, own): (Vec<_>, Vec<_>) = args.into_iter().partition(is_look);
    let f = match (f.to_string().as_str(), own.iter().map(Arg::name).find(|l| l.contains("fixed") || l.contains("relative")).as_deref()) {
        ("custom", Some("fixed_size")) => format_ident!("custom_fixed"),
        ("custom", Some(_)) => format_ident!("custom_relative_to"),
        // `.system(.body, design: .serif)`
        ("system", None) if own.first().is_some_and(|a| a.value.to_string().starts_with('.')) => format_ident!("from"),
        _ => f,
    };
    let own = own.iter().map(|a| a.value(if a.label.is_none() && f == "from" { "font" } else { "" }, "")).collect::<Result<Vec<_>>>()?;
    let (names, looks) = (rest.iter().map(Arg::setter).collect::<Result<Vec<_>>>()?, rest.iter().map(|a| a.value("", "")).collect::<Result<Vec<_>>>()?);
    Ok(quote!(#ty::#f(#(#own),*)#(.#names(#looks))*))
}

/// Constructors that Swift tells apart by the labels of their arguments.
fn named_by_labels(ty: &TokenStream, f: &Ident, args: &[Arg]) -> Result<Option<TokenStream>> {
    let has = |l: &str| args.iter().any(|a| a.label(l));
    let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value("", ""));
    let kind = ty.to_string();
    Ok(Some(match (kind.as_str(), f.to_string().as_str()) {
        ("Animation", "spring") if has("duration") || has("bounce") => {
            let (duration, bounce) = (pick("duration", quote!(0.5))?, pick("bounce", quote!(0.0))?);
            quote!(#ty::spring_bounce(#duration, #bounce))
        }
        ("Transition", "move") => {
            let edge = pick("edge", quote!(Edge::LEADING))?;
            quote!(#ty::move_edge(#edge))
        }
        ("Transition", "scale") => {
            let (scale, anchor) = (pick("scale", quote!(0.0))?, pick("anchor", quote!(Alignment::CENTER))?);
            quote!(#ty::scale(#scale, #anchor))
        }
        ("Transition", "offset") => {
            let (x, y) = (pick("x", quote!(0.0))?, pick("y", quote!(0.0))?);
            quote!(#ty::offset(#x, #y))
        }
        ("SensoryFeedback", "impact") => {
            let weight =
                args.iter().find(|a| a.label("weight")).map_or(Ok(quote!(ImpactWeight::MEDIUM)), |a| argument(a.value.clone(), Some("ImpactWeight")))?;
            let intensity = pick("intensity", quote!(1.0))?;
            quote!(#ty::impact(#weight, #intensity))
        }
        ("TimelineSchedule", "animation") => {
            let (interval, paused) = (pick("minimum_interval", quote!(0.0))?, pick("paused", quote!(false))?);
            quote!(#ty::animation(#interval, #paused))
        }
        _ => return Ok(None),
    }))
}

pub struct Arg {
    pub label: Option<Ident>,
    pub value: TokenStream,
}
impl Arg {
    pub fn span(&self) -> Span {
        self.label.as_ref().map(Ident::span).or(self.value.clone().into_iter().next().map(|t| t.span())).unwrap_or(Span::call_site())
    }
    fn label(&self, l: &str) -> bool {
        self.label.as_ref().is_some_and(|i| snake(&i.to_string()) == l)
    }
    /// The method that sets it.
    fn setter(&self) -> Result<Ident> {
        match self.name() {
            n if n.is_empty() => Err(Error::new(self.span(), "this value needs a label")),
            n => Ok(format_ident!("{}", n)),
        }
    }
    fn name(&self) -> String {
        self.label.as_ref().map(|i| snake(&i.to_string())).unwrap_or_default()
    }
    /// The argument as something to run: `{ .. }`, or a closure.
    fn action(&self) -> Result<TokenStream> {
        let tokens: Vec<T> = self.value.clone().into_iter().collect();
        match &tokens[..] {
            [T::Group(g)] if g.delimiter() == Delimiter::Brace => action(g.stream(), ""),
            _ => rust(self.value.clone()),
        }
    }
    /// The argument as Rust, resolving `.name` for the position it is in.
    fn value(&self, callee: &str, label: &str) -> Result<TokenStream> {
        let label = if label.is_empty() { self.name() } else { label.to_string() };
        // Seconds and shares can be whole numbers, as in Swift.
        if ["duration", "response", "damping_fraction", "bounce"].contains(&label.as_str())
            && let Ok(number) = syn::parse2::<syn::LitInt>(self.value.clone())
            && number.suffix().is_empty()
        {
            return Ok(syn::LitFloat::new(&format!("{number}.0"), number.span()).to_token_stream());
        }
        let value = argument(self.value.clone(), dot_type(callee, &label)).unwrap_or_else(check::wrong);
        // As with views, a label that is none spoils nothing else.
        let is_label =
            label.is_empty() && matches!(callee, "Button" | "Toggle" | "Stepper" | "NavigationLink" | "Menu" | "Link" | "ShareLink" | "PhotosPicker");
        let is_expression = is_label && ident(self.value.clone().into_iter().next().as_ref()).is_some_and(|i| i != "move");
        Ok(if is_expression { quote_spanned!(self.span()=> ::rustui::view::given_label(#value)) } else { value })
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
    match label {
        "inner_radius" | "outer_radius" | "width" if is_mark(callee) => return Some("MarkDimension"),
        "by" => return Some("PlottableValue"),
        _ if is_mark(callee) => return Some("PlottableValue"),
        _ => {}
    }
    Some(match (callee, label) {
        ("accessibility_label" | "accessibility_value" | "accessibility_hint", "") | ("accessibility_action", "named") => TEXT,
        ("accessibility_element", _) => "AccessibilityChildBehavior",
        ("accessibility_add_traits" | "accessibility_remove_traits", _) => "AccessibilityTraits",
        ("accessibility_action", _) => "AccessibilityActionKind",
        (_, "placement") => "ToolbarItemPlacement",
        (_, "insertion" | "removal") => "Transition",
        ("", "from" | "edge") => "Edge",
        (_, "coordinate_space") => "CoordinateSpace",
        ("StrokeStyle", "line_cap") => "LineCap",
        ("StrokeStyle", "line_join") => "LineJoin",
        ("blend_mode", _) => "BlendMode",
        ("content_transition", _) => "ContentTransition",
        ("symbol_effect", "") => "SymbolEffect",
        ("sensory_feedback", _) => "SensoryFeedback",
        ("TimelineView", "") => "TimelineSchedule",
        ("navigation_transition", _) => "NavigationTransition",
        ("scroll_edge_effect_style", "") => "ScrollEdgeEffectStyle",
        ("scroll_edge_effect_style", "for") => "Edge",
        (_, "spring") | ("reset", _) => "Animation",
        (_, "properties") => "MatchedGeometryProperties",
        ("ToolbarSpacer", _) => "SpacerSizing",
        ("tab_bar_minimize_behavior", _) => "TabBarMinimizeBehavior",
        (
            "Text" | "Button" | "Toggle" | "Stepper" | "TextField" | "SecureField" | "Section" | "DisclosureGroup" | "Label" | "NavigationLink" | "Menu"
            | "Tab",
            "",
        ) => TEXT,
        (
            "Picker"
            | "DatePicker"
            | "ColorPicker"
            | "LabeledContent"
            | "GroupBox"
            | "ContentUnavailableView"
            | "Link"
            | "ShareLink"
            | "PhotosPicker"
            | "ProgressView",
            "",
        ) => TEXT,
        ("LabeledContent", "value") | ("ContentUnavailableView", "description") | (_, "header") | ("badge", _) => TEXT,
        ("navigation_title" | "navigation_subtitle" | "tab_item" | "alert" | "confirmation_dialog" | TEXT, "")
        | ("alert", "message")
        | ("searchable", "prompt")
        | (_, "footer") => TEXT,
        ("Image", "") => "ImageResource",
        ("Color", "") => "Color",
        ("GridItem", "") => "GridItem",
        ("VStack" | "LazyVStack" | "LazyVGrid", "alignment") | ("grid_column_alignment" | "alignment_guide", _) => "HorizontalAlignment",
        ("HStack" | "LazyHStack" | "LazyHGrid" | "GridRow", "alignment") => "VerticalAlignment",
        ("grid_cell_anchor", _) => "Alignment",
        ("swipe_actions", "edge") => "HorizontalEdge",
        ("safe_area_inset", "edge") => "Edge",
        ("safe_area_inset", "alignment") => "HorizontalAlignment",
        ("redacted", _) => "RedactionReasons",
        ("list_section_spacing", _) => "ListSectionSpacing",
        ("keyboard_shortcut", "modifiers") => "EventModifiers",
        ("keyboard_shortcut", _) => "KeyEquivalent",
        ("hover_effect", _) => "HoverEffect",
        ("rendering_mode", _) => "TemplateRenderingMode",
        ("interpolation", _) => "Interpolation",
        ("list_row_background", _) => "Color",
        ("confirmation_dialog", "title_visibility") => "Visibility",
        ("list_row_separator" | "presentation_drag_indicator" | "scroll_indicators" | "scroll_content_background", "") => "Visibility",
        ("list_style", _) => "ListStyle",
        ("tab_view_style", _) => "TabViewStyle",
        ("menu_order", _) => "MenuOrder",
        ("navigation_split_view_style", _) => "NavigationSplitViewStyle",
        ("toggle_style", _) => "ToggleStyle",
        ("label_style", _) => "LabelStyle",
        ("progress_view_style", _) => "ProgressViewStyle",
        ("gauge_style", _) => "GaugeStyle",
        ("date_picker_style", _) => "DatePickerStyle",
        (_, "displayed_components") => "DatePickerComponents",
        ("scroll_target_behavior", _) => "ScrollTargetBehavior",
        ("default_scroll_anchor", _) => "Alignment",
        ("container_relative_frame", "") | ("ViewThatFits", "in") => "Axis",
        ("Text", "format") => "FormatStyle",
        (_, "date") => "DateStyle",
        (_, "time") => "TimeStyle",
        (_, "alignment" | "anchor" | "start_point" | "end_point" | "center") => "Alignment",
        ("font_design", _) | (_, "design") => "FontDesign",
        ("symbol", "") => "ChartSymbol",
        ("interpolation_method", _) => "InterpolationMethod",
        ("annotation", _) => "Alignment",
        ("chart_x_axis" | "chart_y_axis" | "chart_legend", _) => "Visibility",
        ("chart_x_axis_label" | "chart_y_axis_label", _) => TEXT,
        ("font_width", _) => "FontWidth",
        (_, "relative_to") => "Font",
        ("text_case", _) => "TextCase",
        ("toolbar" | "toolbar_visibility", "") => "Visibility",
        ("toolbar_background_visibility", "") => "Visibility",
        ("toolbar_color_scheme", "") => "ColorScheme",
        ("toolbar" | "toolbar_visibility" | "toolbar_background" | "toolbar_background_visibility" | "toolbar_color_scheme", "for") => "ToolbarPlacement",
        ("image_scale", _) => "ImageScale",
        ("search_scopes", "activation") => "SearchScopeActivation",
        ("truncation_mode", _) => "TruncationMode",
        ("text_selection", _) => "TextSelectability",
        (_, "pattern") => "LinePattern",
        (_, "transaction") => "Animation",
        (_, "pinned_views") => "PinnedScrollableViews",
        (_, "cache_policy") => "CachePolicy",
        ("map_style", _) => "MapStyle",
        ("Map", "position") => "MapCameraPosition",
        (_, "matching") | ("", "of") => "PhotosPickerFilter",
        (_, "allowed_content_types" | "content_type") => "UTType",
        (_, "image") => "ImageResource",
        (_, "color" | "colors") => "Color",
        (_, "edges") | ("padding" | "content_margins" | "safe_area_padding", _) => "Edge",
        (_, "content_mode") | ("aspect_ratio", _) => "ContentMode",
        ("frame", _) | (_, "width" | "height") => "f64",
        (_, "weight") | ("font_weight" | "weight", _) => "FontWeight",
        ("font", _) => "Font",
        ("glass_effect" | "background", "in") => "GlassOutline",
        ("dynamic_type_size", _) => "DynamicTypeSize",
        (
            "foreground_style"
            | "toolbar_background"
            | "tint"
            | "fill"
            | "stroke"
            | "stroke_border"
            | "border"
            | "background"
            | "overlay"
            | "color_multiply"
            | "presentation_background",
            _,
        ) => "Color",
        ("multiline_text_alignment", _) => "TextAlignment",
        ("button_style", _) => "ButtonStyle",
        ("glass_effect", _) => "Glass",
        ("control_size", _) => "ControlSize",
        ("button_border_shape", _) => "ButtonBorderShape",
        ("button_repeat_behavior", _) => "ButtonRepeatBehavior",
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
        ("rotation_effect" | "hue_rotation", _) | (_, "angle" | "start_angle" | "end_angle" | "minimum_angle_delta") => "Angle",
        // `.constant(true)`
        (_, "is_on" | "is_presented" | "selection" | "text") | ("Slider" | "Stepper", "value") => "Binding",
        _ => return None,
    })
}

/// `BarMark` and the like.
fn is_mark(callee: &str) -> bool {
    ["BarMark", "LineMark", "AreaMark", "PointMark", "RuleMark", "SectorMark"].contains(&callee)
}
/// Labels that are set with a method after construction.
pub fn is_setter(callee: &str, label: &str) -> bool {
    // All that a mark of a chart has is named.
    if is_mark(callee) {
        return true;
    }
    matches!(label, "alignment" | "spacing" | "pinned_views" | "min_length" | "shows_indicators" | "step" | "footer" | "placement" | "axis")
        || matches!(label, "minimum_value_label" | "maximum_value_label" | "current_value_label" | "on_editing_changed" | "displayed_components")
        || matches!(label, "horizontal_spacing" | "vertical_spacing" | "supports_opacity" | "total")
        || matches!(label, "trigger" | "repeating" | "minimum_distance" | "maximum_distance" | "coordinate_space" | "minimum_duration")
        || matches!(label, "minimum_scale_delta" | "minimum_angle_delta" | "line_width" | "line_cap" | "line_join" | "miter_limit" | "dash" | "dash_phase")
        || matches!((callee, label), ("Tab", "value") | ("TextField" | "SecureField", "prompt"))
        || matches!((callee, label), ("TapGesture" | "SpatialTapGesture", "count") | ("SpringKeyframe", "spring"))
        || matches!((callee, label), ("AngularGradient", "start_angle" | "end_angle" | "angle"))
        || callee == "UnevenRoundedRectangle" && label.ends_with("_radius")
        || matches!((callee, label), ("AsyncImage", "scale" | "transaction") | ("UrlRequest", "cache_policy" | "timeout"))
        || matches!((callee, label), ("PhotosPicker", "max_selection_count" | "matching"))
        || matches!((callee, label), ("DisclosureGroup" | "Section", "is_expanded"))
        || matches!((callee, label), ("NavigationSplitView", "column_visibility" | "preferred_compact_column"))
        || matches!((callee, label), ("TabView" | "List", "selection") | ("NavigationStack", "path") | ("ContentUnavailableView", "description" | "actions"))
}

fn constructor(name: &str, path: TokenStream, args: Vec<Arg>, body: Option<TokenStream>, blocks: Vec<(String, TokenStream)>) -> Result<TokenStream> {
    let has = |l: &str| args.iter().any(|a| a.label(l));
    if name == "Color" && has("red") {
        let part = |l: &str| args.iter().find(|a| a.label(l)).map_or(Ok(quote!(1)), |a| a.value(name, ""));
        let (red, green, blue, opacity) = (part("red")?, part("green")?, part("blue")?, part("opacity")?);
        return Ok(quote!(#path::rgba((#red) as f32, (#green) as f32, (#blue) as f32, (#opacity) as f32)));
    }
    let mut path = path;
    let mut positional = Vec::new();
    let mut setters = TokenStream::new();
    let mut keyed = false;
    for a in &args {
        let l = a.name();
        match (name, l.as_str()) {
            ("Image", "system_name") => {
                let v = a.value(name, "")?;
                return Ok(quote!(#path::system(#v)));
            }
            ("Image", "decorative") => {
                let v = argument(a.value.clone(), Some("ImageResource"))?;
                return Ok(quote!(#path::decorative(#v)));
            }
            ("AttributedString", "markdown") => {
                let v = a.value(name, "")?;
                return Ok(quote!(#path::markdown(#v)));
            }
            ("Text", "format") => {
                let (value, style) = (positional.remove(0), a.value(name, "")?);
                positional.push(quote!(LocalizedStringResource::formatted(#value, #style)));
            }
            // A field of the value, which is not an argument by itself.
            ("KeyframeTrack", "") => {}
            ("TextField", "format") => {
                let v = a.value("Text", "format")?;
                positional.push(v);
                path = quote!(::rustui::views::FormattedField);
            }
            ("Tab", "role") => {
                if positional.is_empty() {
                    positional.extend([quote!("Search"), quote!("magnifyingglass")]);
                }
                setters.extend(quote!(.searches()));
            }
            ("Button", "action") => positional.push(a.action()?),
            ("Button", "role") => {
                if a.value.to_string().contains("destructive") {
                    setters.extend(quote!(.destructive()));
                } else if a.value.to_string().contains("cancel") {
                    setters.extend(quote!(.cancel()));
                }
            }
            ("ScrollView", "") => {
                let axis = a.value(name, "")?;
                setters.extend(quote!(.axis(#axis)));
            }
            ("DatePicker", "in") => {
                let range = a.value(name, "")?;
                setters.extend(quote!(.range(#range)));
            }
            ("ViewThatFits", "in") => {
                let axis = a.value(name, "")?;
                setters.extend(quote!(.axis(#axis)));
            }
            ("Stepper", "on_increment" | "on_decrement") => positional.push(a.action()?),
            _ if is_setter(name, &l) => {
                let f = format_ident!("{}", l);
                let v = if l.starts_with("on_") { a.action()? } else { a.value(name, "")? };
                setters.extend(quote!(.#f(#v)));
            }
            _ => {
                keyed |= name == "ForEach" && l == "id";
                positional.push(a.value(name, "")?);
            }
        }
    }
    let mut label = None;
    let mut header = None;
    let mut placeholder = None;
    let mut icon = None;
    for (l, block) in blocks {
        match l.as_str() {
            "placeholder" => placeholder = Some(views(block)?),
            "label" => label = Some(views(block)?),
            "header" => header = Some(views(block)?),
            "icon" if name == "Label" => icon = Some(views(block)?),
            l => {
                let f = format_ident!("{}", l);
                let v = match (name, l) {
                    (_, l) if l.starts_with("on_") => action(block, "")?,
                    ("PhaseAnimator", "animation") => animation_closure(block)?,
                    ("KeyframeAnimator", "keyframes") => tracks_closure(block)?,
                    _ => views(block)?,
                };
                setters.extend(quote!(.#f(#v)));
            }
        }
    }
    let labelled = |mut positional: Vec<TokenStream>| {
        // A title and a system image.
        if positional.len() == 2 {
            let (title, icon) = (positional.remove(0), positional.remove(0));
            positional.push(quote!(::rustui::views::Label(#title, #icon)));
        }
        positional
    };
    match (name, body) {
        ("Label", Some(body)) => {
            let title = views(body)?;
            let Some(icon) = icon else { return Err(Error::new_spanned(&path, "a label with views needs an icon too: `Label { .. } icon: { .. }`")) };
            Ok(quote!(::rustui::views::LabelViews(#title, #icon)))
        }
        ("AnyLayout", Some(body)) => {
            let content = views(body)?;
            Ok(quote!(#path(#(#positional),*).content(#content)))
        }
        ("ContentUnavailableView", Some(body)) => {
            let label = views(body)?;
            Ok(quote!(#path::label(#label)#setters))
        }
        ("Canvas", Some(body)) => {
            let f = action(body, "_, _")?;
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("PhaseAnimator" | "KeyframeAnimator" | "TimelineView", Some(body)) => {
            let f = view_closure(body)?;
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("KeyframeTrack", Some(body)) => {
            // `.scale` leads to a field, and nothing to the value itself.
            let field = args.first().map(|a| a.value.clone()).unwrap_or_default();
            let mut frames = Vec::new();
            let mut p = Parser::new(body);
            while !p.done() {
                if is_punct(p.peek(), ';') || is_punct(p.peek(), ',') { p.at += 1 } else { frames.push(view(&mut p)?) }
            }
            Ok(quote!(#path(|value| &mut (*value) #field, [#(#frames),*])))
        }
        ("ProgressView", body) => {
            let value = args.iter().find(|a| a.label("value")).map(|a| a.value(name, "")).transpose()?;
            let title = args.iter().find(|a| a.label.is_none()).map(|a| a.value(name, "")).transpose()?;
            let label = body.map(views).transpose()?.or(title).map(|t| quote!(.label(#t)));
            let v = value.map_or(quote!(::core::option::Option::None), |v| quote!(::core::option::Option::Some(#v)));
            Ok(quote!(#path(#v)#label #setters))
        }
        ("Picker", None) if has("options") => Ok(quote!(::rustui::views::PickerOptions(#(#positional),*)#setters)),
        ("Picker", Some(body)) => {
            if positional.len() == 1 {
                positional.insert(0, quote!(::std::string::String::new()));
            }
            let content = views(body)?;
            Ok(quote!(#path(#(#positional,)* #content)#setters))
        }
        ("Gauge", body) => {
            if !has("in") {
                positional.push(quote!(0.0..=1.0));
            }
            let label = views(body.unwrap_or_default())?;
            Ok(quote!(#path(#(#positional,)* #label)#setters))
        }
        ("Slider", body) => {
            if !has("in") {
                positional.push(quote!(0.0..=1.0));
            }
            let label = body.map(views).transpose()?.map(|label| quote!(.label(#label)));
            Ok(quote!(#path(#(#positional),*)#label #setters))
        }
        ("Stepper", _) if has("on_increment") => Ok(quote!(::rustui::views::StepperActions(#(#positional),*)#setters)),
        ("Stepper", _) if has("value") && !has("in") => Ok(quote!(::rustui::views::StepperUnbounded(#(#positional),*)#setters)),
        ("NavigationLink", body) if has("value") => {
            if let Some(body) = body {
                positional.insert(0, views(body)?);
            }
            Ok(quote!(#path::value(#(#positional),*)))
        }
        ("ShareLink", body) => {
            if positional.len() == 1 {
                let label = body.map_or(Ok(quote!(::rustui::views::ShareLabel())), views)?;
                positional.insert(0, label);
            }
            Ok(quote!(#path(#(#positional),*)))
        }
        ("List", Some(body)) if !positional.is_empty() && !has("children") => {
            let f = view_closure(body)?;
            let each = if has("id") { quote!(ForEachBy) } else { quote!(ForEach) };
            Ok(quote!(#path(::rustui::views::#each(#(#positional,)* #f))#setters))
        }
        ("Menu", Some(body)) => {
            positional = match label {
                Some(l) => vec![l],
                None => labelled(positional),
            };
            let content = views(body)?;
            Ok(quote!(#path(#(#positional,)* #content)#setters))
        }
        ("Button", Some(body)) => {
            positional = match label {
                Some(l) => vec![l],
                None => labelled(positional),
            };
            let f = action(body, "")?;
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("NavigationLink", Some(body)) => {
            positional.splice(0..0, label);
            let f = view_closure(body)?;
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("AsyncImage", Some(body)) => {
            let f = view_closure(body)?;
            Ok(match placeholder {
                Some(placeholder) => quote!(#path::content(#(#positional,)* #f, #placeholder)#setters),
                None => quote!(#path::phases(#(#positional,)* #f)#setters),
            })
        }
        // Data goes by its order: two sales can be equal.
        ("Chart", Some(body)) if !positional.is_empty() => {
            let (params, marks) = parameters(body);
            let marks = binding(&params.to_token_stream(), || views(marks))?;
            let f = closure(quote!(|(_, #params)|), marks);
            Ok(quote!(#path(::rustui::views::ForEachBy(
                ::core::iter::Iterator::enumerate(::core::iter::IntoIterator::into_iter(#(#positional),*)),
                |(i, _)| *i,
                #f
            ))#setters))
        }
        ("OutlineGroup", Some(body)) => {
            let f = view_closure(body)?;
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        // `DisclosureGroup { content } label: { .. }`
        ("DisclosureGroup", Some(body)) => {
            let content = views(body)?;
            positional.splice(0..0, label);
            Ok(quote!(#path(#(#positional,)* #content)#setters))
        }
        ("List", Some(body)) if has("children") => {
            let f = view_closure(body)?;
            Ok(quote!(#path(::rustui::views::OutlineGroup(#(#positional,)* #f))#setters))
        }
        ("ForEach" | "GeometryReader" | "ScrollViewReader", Some(body)) => {
            let f = view_closure(body)?;
            if keyed {
                path = quote!(::rustui::views::ForEachBy);
            }
            Ok(quote!(#path(#(#positional,)* #f)#setters))
        }
        ("Toggle" | "ColorPicker" | "PhotosPicker", Some(body)) => {
            let l = views(body)?;
            Ok(quote!(#path(#l, #(#positional),*)#setters))
        }
        ("Section" | "GroupBox", Some(body)) => {
            let content = views(body)?;
            let header = header.or(label).or(positional.pop()).unwrap_or_else(|| quote!(()));
            Ok(quote!(#path(#header, #content)#setters))
        }
        // `Composer { |text| self.send(text) }`, or `Rows { |item| Text(item) }`.
        ("", Some(body)) if is_punct(body.clone().into_iter().next().as_ref(), '|') => {
            let shows = parameters(body.clone()).1;
            let f = if is_views(shows) { view_closure(body)? } else { closure_with(body, "")? };
            Ok(quote!(#path(#(#positional,)* #f)#setters))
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
        let Some(name) = ident(p.peek()).filter(|i| !is_type_name(i)).cloned() else {
            // A tuple index.
            if matches!(p.peek(), Some(T::Literal(_))) {
                out.extend(dot);
                out.extend(p.next());
                continue;
            }
            if check::in_editor() {
                out.extend(dot);
                break;
            }
            check::report(dot.map_or(Span::call_site(), |d| d.span()), "expected a modifier after this dot");
            break;
        };
        p.at += 1;
        let args = p.group(Delimiter::Parenthesis);
        let trailing = p.group(Delimiter::Brace);
        if args.is_none() && trailing.is_none() {
            out = quote!(#out.#name);
            continue;
        }
        let parentheses = args.as_ref().map(Group::span);
        let args = args.map(|g| arguments(g.stream())).unwrap_or_default();
        // `{ actions } message: { text }`.
        const SECOND: [&str; 7] = ["preview", "message", "animation", "keyframes", "onPressingChanged", "isTargeted", "action"];
        let second = match (ident(p.peek()), p.look(2)) {
            (Some(i), Some(T::Group(g)))
                if trailing.is_some() && is_punct(p.look(1), ':') && g.delimiter() == Delimiter::Brace && SECOND.iter().any(|s| i == s) =>
            {
                p.at += 2;
                p.group(Delimiter::Brace)
            }
            _ => None,
        };
        let (name, args) = known_modifier(name, args);
        out = modifier(out, &renamed(&name), args, trailing, second).unwrap_or_else(check::wrong);
        out = in_place(out, parentheses);
    }
    Ok(out)
}

/// Checks how a modifier is written. One that nobody knows may still be a
/// method, but then `.name` in its arguments stands for nothing.
fn known_modifier(name: Ident, args: Vec<Arg>) -> (Ident, Vec<Arg>) {
    let f = snake(&name.to_string());
    if check::is_known(&f) {
        return (name, check::arguments(&f, args));
    }
    let lost = |a: &Arg| is_punct(a.value.clone().into_iter().next().as_ref(), '.') && dot_type(&f, &a.name()).is_none();
    match check::meant(&f) {
        Some(meant) if args.iter().any(lost) && !check::in_editor() => {
            check::report(name.span(), format!("there is no modifier `.{name}`; did you mean `.{meant}`?"));
            let name = Ident::new(meant, name.span());
            (name, check::arguments(&snake(meant), args))
        }
        _ => (name, args),
    }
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
                let (l, v) = (a.setter()?, a.value(&name, "")?);
                spec.extend(quote!(.#l(#v)));
            }
            quote!(#out.#f(#spec))
        }
        "padding" | "content_margins" | "safe_area_padding" => {
            let v = values()?;
            match &v[..] {
                [] => quote!(#out.#f(())),
                [one] => quote!(#out.#f(#one)),
                many => quote!(#out.#f((#(#many),*))),
            }
        }
        "alert" | "confirmation_dialog" if body.is_some() => {
            let shown = args.iter().filter(|a| !a.label("message")).map(|a| a.value(&name, "")).collect::<Result<Vec<_>>>()?;
            let actions = views(body.unwrap_or_default())?;
            // `message: { Text("..") }`, or `message: ".."` among the arguments.
            let message = match args.iter().find(|a| a.label("message")) {
                Some(text) => text.value(&name, "").map(|t| quote!(::rustui::views::Text(#t)))?,
                None => views(message.map(|g| g.stream()).unwrap_or_default())?,
            };
            let f = if name == "alert" || shown.len() == 3 { format_ident!("{}_with", name) } else { f.clone() };
            quote!(#out.#f(#(#shown,)* #actions, #message))
        }
        // `.underline(self.on, pattern: .dot, color: .red)`
        "underline" | "strikethrough" if !args.is_empty() => {
            let pick = |l: &str| args.iter().find(|a| a.name() == l).map(|a| a.value(&name, "")).transpose();
            let on = pick("")?.unwrap_or(quote!(true));
            let pattern = pick("pattern")?.unwrap_or(quote!(LinePattern::SOLID));
            let color = pick("color")?.map_or(quote!(::core::option::Option::None), |c| quote!(::core::option::Option::Some(#c)));
            let f = format_ident!("{}_style", name);
            quote!(#out.#f((#on).then(|| LineStyle(#pattern, #color))))
        }
        "line_limit" if args.len() == 2 => {
            let v = values()?;
            quote!(#out.line_limit_reserving(#(#v),*))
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
            quote!(#out.#f(::rustui::views::Shape::fill(#shape, #fill)))
        }
        "background" | "overlay" => {
            let content = match body {
                // Unlike `.background(.red)` this is a view, which stays where it is.
                Some(b) if name == "background" => {
                    let content = views(b)?;
                    quote!((#content,))
                }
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
        "repeat_forever" => {
            let back = args.first().map_or(Ok(quote!(true)), |a| a.value(&name, ""))?;
            quote!(#out.#f(#back))
        }
        "repeat_count" if args.len() == 1 => {
            let v = values()?;
            quote!(#out.#f(#(#v),*, true))
        }
        "gesture" | "high_priority_gesture" | "simultaneous_gesture" => {
            let v = values()?;
            quote!(#out.#f(#(#v),*))
        }
        "updating" if body.is_some() => {
            let v = values()?;
            let update = closure_with(body.unwrap_or_default(), "_, _, _")?;
            quote!(#out.#f(#(#v,)* #update))
        }
        "map" if body.is_some() => {
            let map = closure_with(body.unwrap_or_default(), "_")?;
            quote!(#out.#f(#map))
        }
        "on_long_press_gesture" if !args.is_empty() || message.is_some() => {
            let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value(&name, ""));
            let (duration, distance) = (pick("minimum_duration", quote!(0.5))?, pick("maximum_distance", quote!(10.0))?);
            let run = action(body.unwrap_or_default(), "")?;
            let pressing = message.map_or(Ok(quote!(|_| {})), |g| action(g.stream(), "_"))?;
            quote!(#out.on_long_press_gesture_with(#duration, #distance, #run, #pressing))
        }
        "phase_animator" => {
            let phases = args.iter().find(|a| a.label.is_none()).map_or(Ok(quote!(())), |a| a.value(&name, ""))?;
            let trigger = args.iter().find(|a| a.label("trigger")).map(|a| a.value(&name, "")).transpose()?.map(|t| quote!(.trigger(#t)));
            let content = view_closure(body.unwrap_or_default())?;
            let animation = message.map(|g| animation_closure(g.stream())).transpose()?.map(|a| quote!(.animation(#a)));
            quote!(#out.#f(#phases, #content)#trigger #animation)
        }
        "keyframe_animator" => {
            let pick = |l: &str| args.iter().find(|a| a.label(l)).map(|a| a.value(&name, "")).transpose();
            let initial = pick("initial_value")?.ok_or_else(|| Error::new(f.span(), "`.keyframeAnimator` needs `initialValue:`"))?;
            let trigger = pick("trigger")?.map(|t| quote!(.trigger(#t)));
            let repeating = pick("repeating")?.map(|r| quote!(.repeating(#r)));
            let content = view_closure(body.unwrap_or_default())?;
            let tracks = tracks_closure(message.map(|g| g.stream()).unwrap_or_default())?;
            quote!(#out.#f(#initial, #content)#trigger #repeating.keyframes(#tracks))
        }
        "matched_geometry_effect" if args.len() > 2 => {
            let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value(&name, ""));
            let (id, within) = (pick("id", quote!(()))?, pick("in", quote!(()))?);
            let (properties, anchor) = (pick("properties", quote!(MatchedGeometryProperties::FRAME))?, pick("anchor", quote!(Alignment::CENTER))?);
            let source = pick("is_source", quote!(true))?;
            quote!(#out.matched_geometry_effect_with(#id, #within, #properties, #anchor, #source))
        }
        "sensory_feedback" if body.is_some() => {
            let v = values()?;
            let kind = closure_with(body.unwrap_or_default(), "_, _")?;
            quote!(#out.sensory_feedback_for(#(#v,)* #kind))
        }
        "drop_destination" => {
            let ty = args.iter().find(|a| a.label("for")).map_or(quote!(_), |a| a.value.clone());
            let run = closure_with(body.unwrap_or_default(), "_, _")?;
            let targeted = message.map_or(Ok(quote!(|_| {})), |g| action(g.stream(), "_"))?;
            quote!(#out.#f::<#ty>(#run, #targeted))
        }
        "draggable" if body.is_some() => {
            let v = values()?;
            let preview = views(body.unwrap_or_default())?;
            quote!(#out.draggable_preview(#(#v,)* #preview))
        }
        "scale_effect" if args.iter().any(|a| a.label("x") || a.label("y")) => {
            let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value(&name, ""));
            let (x, y, anchor) = (pick("x", quote!(1.0))?, pick("y", quote!(1.0))?, pick("anchor", quote!(Alignment::CENTER))?);
            quote!(#out.scale_effect_xy(#x, #y, #anchor))
        }
        "scale_effect" | "rotation_effect" if args.len() == 2 => {
            let (v, anchored) = (values()?, format_ident!("{}_anchor", name));
            quote!(#out.#anchored(#(#v),*))
        }
        "rotation_3d_effect" => {
            let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value(&name, ""));
            let angle = args.iter().find(|a| a.label.is_none()).map_or(Ok(quote!(0.0)), |a| argument(a.value.clone(), Some("Angle")))?;
            let axis = match args.iter().find(|a| a.label("axis")).map(|a| a.value.clone().into_iter().collect::<Vec<T>>()).as_deref() {
                // `(x: 0, y: 1, z: 0)`
                Some([T::Group(g)]) if g.delimiter() == Delimiter::Parenthesis => {
                    let parts = arguments(g.stream()).iter().map(|a| rust(a.value.clone())).collect::<Result<Vec<_>>>()?;
                    quote!((#(#parts),*))
                }
                Some(other) => rust(other.iter().cloned().collect())?,
                None => return Err(Error::new(f.span(), "`.rotation3DEffect` needs `axis: (x, y, z)`")),
            };
            if args.len() == 2 {
                return Ok(quote!(#out.#f(#angle, #axis)));
            }
            let (anchor, depth) = (pick("anchor", quote!(Alignment::CENTER))?, pick("anchor_z", quote!(0.0))?);
            let perspective = pick("perspective", quote!(1.0))?;
            quote!(#out.rotation_3d_effect_with(#angle, #axis, #anchor, #depth, #perspective))
        }
        "mask" => {
            let content = match body {
                Some(b) => views(b)?,
                None => args.iter().find(|a| a.label.is_none()).map_or(Ok(quote!(())), |a| a.value(&name, "content"))?,
            };
            match args.iter().find(|a| a.label("alignment")) {
                Some(a) => {
                    let v = a.value(&name, "")?;
                    quote!(#out.mask_aligned(#v, #content))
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
        "swipe_actions" => {
            let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value(&name, ""));
            let (edge, full) = (pick("edge", quote!(HorizontalEdge::TRAILING))?, pick("allows_full_swipe", quote!(true))?);
            let actions = views(body.unwrap_or_default())?;
            quote!(#out.#f(#edge, #full, #actions))
        }
        "list_row_separator" if args.len() == 2 => {
            let v = values()?;
            quote!(#out.list_row_separator_edges(#(#v),*))
        }
        "photos_picker" => {
            let pick = |l: &str| args.iter().find(|a| a.label(l)).map(|a| a.value(&name, "")).transpose();
            let missing = |l: &str| Error::new(f.span(), format!("`.photosPicker` needs `{l}:`"));
            let shown = pick("is_presented")?.ok_or_else(|| missing("isPresented"))?;
            let selection = pick("selection")?.ok_or_else(|| missing("selection"))?;
            let none = || quote!(::core::option::Option::None);
            let most = pick("max_selection_count")?.map_or_else(none, |n| quote!(::core::option::Option::Some(#n)));
            let filter = pick("matching")?.unwrap_or_else(none);
            quote!(#out.#f(#shown, #selection, #most, #filter))
        }
        "file_importer" | "file_exporter" => {
            let (v, run) = (values()?, action(body.unwrap_or_default(), "_")?);
            let several = args.iter().any(|a| a.label("allows_multiple_selection"));
            let f = if several { format_ident!("file_importer_multiple") } else { f.clone() };
            quote!(#out.#f(#(#v,)* #run))
        }
        "sheet" | "full_screen_cover" if body.is_some() => {
            let content = view_closure(body.unwrap_or_default())?;
            let first = args.first().ok_or_else(|| Error::new(f.span(), "this needs `isPresented:` or `item:`"))?;
            let v = first.value(&name, "")?;
            match args.iter().find(|a| a.label("on_dismiss")) {
                _ if first.label("item") => {
                    let f = format_ident!("{}_item", name);
                    quote!(#out.#f(#v, #content))
                }
                Some(a) => {
                    let (f, run) = (format_ident!("{}_dismissed", name), a.action()?);
                    quote!(#out.#f(#v, #run, #content))
                }
                None => quote!(#out.#f(#v, #content)),
            }
        }
        "navigation_destination" if body.is_some() => {
            let content = view_closure(body.unwrap_or_default())?;
            let first = args.first().ok_or_else(|| Error::new(f.span(), "this needs `for:`, `isPresented:` or `item:`"))?;
            if first.label("for") {
                let ty = &first.value;
                return Ok(quote!(#out.#f::<#ty, _>(#content)));
            }
            let v = first.value(&name, "")?;
            let f = format_ident!("navigation_destination_{}", if first.label("item") { "item" } else { "presented" });
            quote!(#out.#f(#v, #content))
        }
        "presentation_detents" if args.len() == 2 => {
            let v = values()?;
            quote!(#out.presentation_detents_selection(#(#v),*))
        }
        "scroll_position" if args.len() == 1 && args[0].label.is_none() => {
            let v = values()?;
            quote!(#out.scroll_position_goal(#(#v),*))
        }
        "scroll_position" if args.len() == 2 => {
            let v = values()?;
            quote!(#out.scroll_position_anchor(#(#v),*))
        }
        "container_relative_frame" if args.len() > 1 => {
            let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value(&name, ""));
            let axis = args[0].value(&name, "")?;
            let (count, span, spacing) = (pick("count", quote!(1))?, pick("span", quote!(1))?, pick("spacing", quote!(0))?);
            quote!(#out.container_relative_part(#axis, #count, #span, #spacing))
        }
        "safe_area_inset" if args.len() > 1 => {
            let pick = |l: &str, otherwise: TokenStream| args.iter().find(|a| a.label(l)).map_or(Ok(otherwise), |a| a.value(&name, ""));
            let edge = pick("edge", quote!(Edge::BOTTOM))?;
            let is_beside = args.iter().any(|a| a.label("edge") && ["leading", "trailing"].iter().any(|e| a.value.to_string().ends_with(e)));
            let alignment = match args.iter().find(|a| a.label("alignment")) {
                Some(a) if is_beside => argument(a.value.clone(), Some("VerticalAlignment"))?,
                _ => pick("alignment", quote!(HorizontalAlignment::CENTER))?,
            };
            let spacing = pick("spacing", quote!(8))?;
            let bar = views(body.unwrap_or_default())?;
            quote!(#out.safe_area_inset_with(#edge, #alignment, #spacing, #bar))
        }
        // `.keyboardShortcut(.defaultAction)` and `.keyboardShortcut("s", modifiers: [.command])`
        "keyboard_shortcut" => {
            let whole = args.first().is_some_and(|a| ["defaultAction", "cancelAction"].iter().any(|w| a.value.to_string().ends_with(w)));
            match &args[..] {
                [only] if whole => {
                    let v = argument(only.value.clone(), Some("KeyboardShortcut"))?;
                    quote!(#out.#f(#v))
                }
                [_] => {
                    let v = values()?;
                    quote!(#out.#f(#(#v),*))
                }
                _ => {
                    let v = values()?;
                    quote!(#out.keyboard_shortcut_with(#(#v),*))
                }
            }
        }
        "symbol_effect" if args.iter().any(|a| a.label("value")) => {
            let v = values()?;
            quote!(#out.symbol_effect_value(#(#v),*))
        }
        "symbol_effect" if args.len() == 1 => {
            let v = values()?;
            quote!(#out.#f(#(#v),*, true))
        }
        "hover_effect" if args.is_empty() => quote!(#out.#f(HoverEffect::AUTOMATIC)),
        "scroll_clip_disabled" if args.is_empty() => quote!(#out.#f(true)),
        // `.onScrollGeometryChange(for: bool) { |g| .. } action: { |old, new| .. }`
        "on_geometry_change" | "on_scroll_geometry_change" if args.iter().any(|a| a.label("for")) => {
            let ty = args.iter().find(|a| a.label("for")).map(|a| a.value.clone()).unwrap_or_default();
            let of = closure_with(body.unwrap_or_default(), "_")?;
            let Some(change) = message else { return Err(Error::new(f.span(), "this needs `action: { .. }` after its braces")) };
            let run = action(change.stream(), if name == "on_geometry_change" { "_" } else { "_, _" })?;
            quote!(#out.#f::<#ty>(#of, #run))
        }
        "on_scroll_geometry_change" if body.is_some() => {
            let (v, run) = (values()?, action(body.unwrap_or_default(), "_, _")?);
            quote!(#out.#f(#(#v,)* #run))
        }
        "on_scroll_phase_change" if body.is_some() => {
            let body = body.unwrap_or_default();
            let count = parameters(body.clone()).0.map_or(2, |p| p.into_iter().filter(|t| is_punct(Some(t), ',')).count() + 1);
            let (f, run) = (if count > 2 { format_ident!("{}_with", name) } else { f.clone() }, action(body, "_, _")?);
            quote!(#out.#f(#run))
        }
        "on_hover" if body.is_some() => {
            let run = action(body.unwrap_or_default(), "_")?;
            quote!(#out.#f(#run))
        }
        "alignment_guide" if body.is_some() => {
            // `.top` and the like belong to the other direction.
            let words = args.first().map(|a| a.value.to_string()).unwrap_or_default();
            let down = ["top", "bottom", "firstTextBaseline", "lastTextBaseline"].iter().any(|w| words == format!(". {w}") || words == format!(".{w}"));
            let v = match args.first() {
                Some(a) if down => argument(a.value.clone(), Some("VerticalAlignment"))?,
                Some(a) => a.value(&name, "")?,
                None => return Err(Error::new(f.span(), "`.alignmentGuide` needs an alignment")),
            };
            let (params, body) = parameters(body.unwrap_or_default());
            let (params, body) = (params.unwrap_or(quote!(_)), rust(body)?);
            let guide = closure(quote!(|#params|), quote!({ #body }));
            quote!(#out.#f(#v, #guide))
        }
        "interactive_dismiss_disabled" if args.is_empty() => quote!(#out.#f(true)),
        // `.refreshable { .. }`
        "refreshable" if body.is_some() => {
            let body = rust(body.unwrap_or_default())?;
            let work = closure(quote!(||), quote!(async move { #body; }));
            quote!(#out.#f(#work))
        }
        // `.dynamicTypeSize(.small ..= .xxLarge)`
        "dynamic_type_size" if args.iter().any(|a| a.value.to_string().contains("..")) => {
            let range = names_in(args[0].value.clone(), "DynamicTypeSize");
            quote!(#out.#f(#range))
        }
        "accessibility_element" if args.is_empty() => quote!(#out.#f(AccessibilityChildBehavior::IGNORE)),
        "accessibility_action" => {
            let (v, run) = (values()?, action(body.unwrap_or_default(), "")?);
            match &v[..] {
                [] => quote!(#out.#f(AccessibilityActionKind::DEFAULT, #run)),
                [name] if labeled => quote!(#out.accessibility_action_named(#name, #run)),
                kind => quote!(#out.#f(#(#kind),*, #run)),
            }
        }
        "accessibility_adjustable_action" => {
            let run = action(body.unwrap_or_default(), "_")?;
            quote!(#out.#f(#run))
        }
        "accessibility_focused" if args.iter().any(|a| a.label("equals")) => {
            let v = values()?;
            quote!(#out.accessibility_focused_equals(#(#v),*))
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
        // `.foregroundStyle(by: .value("Kind", s.kind))` of a mark in a chart.
        "foreground_style" | "symbol" | "position" if args.len() == 1 && args[0].label("by") => {
            let (f, v) = (format_ident!("{}_by", name), args[0].value(&name, "")?);
            quote!(#out.#f(#v))
        }
        "annotation" => {
            let pick = |l: &str| args.iter().find(|a| a.label(l)).map_or(Ok(quote!(Alignment::CENTER)), |a| a.value(&name, ""));
            let (position, alignment, content) = (pick("position")?, pick("alignment")?, views(body.unwrap_or_default())?);
            quote!(#out.#f(#position, #alignment, #content))
        }
        // `.toolbar(.hidden, for: .tabBar)`
        "toolbar" if body.is_none() => {
            let bars = args[1..].iter().map(|a| a.value(&name, "for")).collect::<Result<Vec<_>>>()?;
            let shown = args[0].value(&name, "")?;
            quote!(#out #(.toolbar_visibility(#shown, #bars))*)
        }
        "toolbar_background" | "toolbar_background_visibility" | "toolbar_color_scheme" if args.len() > 1 => {
            let bars = args[1..].iter().map(|a| a.value(&name, "for")).collect::<Result<Vec<_>>>()?;
            // `.toolbarBackground(.visible, for: ..)` is the older way to say the other.
            if name == "toolbar_background" && ["visible", "hidden", "automatic"].contains(&args[0].value.to_string().trim_start_matches(['.', ' '])) {
                let shown = args[0].value("toolbar_background_visibility", "")?;
                return Ok(quote!(#out #(.toolbar_background_visibility(#shown, #bars))*));
            }
            let value = args[0].value(&name, "")?;
            quote!(#out #(.#f(#value, #bars))*)
        }
        "navigation_bar_back_button_hidden" if args.is_empty() => quote!(#out.#f(true)),
        "search_scopes" if args.len() == 2 => {
            let (v, scopes) = (values()?, views(body.unwrap_or_default())?);
            quote!(#out.search_scopes_activation(#(#v,)* #scopes))
        }
        "searchable" => {
            let pick = |l: &str| args.iter().find(|a| a.label(l)).map(|a| a.value(&name, "")).transpose();
            let text = pick("text")?.ok_or_else(|| Error::new(f.span(), "`.searchable` needs `text: $text`"))?;
            let prompt = pick("prompt")?.unwrap_or(quote!("Search"));
            match pick("is_presented")? {
                Some(presented) => quote!(#out.searchable_presented(#text, #presented, #prompt)),
                None => quote!(#out.#f(#text, #prompt)),
            }
        }
        "on_tap_gesture" if args.iter().any(|a| a.label("count")) => {
            let (count, run) = (args[0].value(&name, "")?, action(body.unwrap_or_default(), "")?);
            quote!(#out.on_tap_gesture_count(#count, #run))
        }
        "context_menu" if message.is_some() => {
            let (items, preview) = (views(body.unwrap_or_default())?, views(message.map(|g| g.stream()).unwrap_or_default())?);
            quote!(#out.context_menu_with_preview(#items, #preview))
        }
        "navigation_split_view_column_width" if labeled => {
            let ideal = args.iter().find(|a| a.label("ideal")).ok_or_else(|| syn::Error::new_spanned(f, "a column needs an `ideal` width"))?;
            let v = ideal.value(&name, "")?;
            quote!(#out.navigation_split_view_column_width(#v))
        }
        "environment" if args.len() == 2 => {
            let key = args[0].value(&name, "")?;
            let ty = args[0].value.to_string().ends_with("SizeClass").then_some("UserInterfaceSizeClass");
            let v = [key, argument(args[1].value.clone(), ty)?];
            quote!(#out.environment_value(#(#v),*))
        }
        "visual_effect" | "scroll_transition" if body.is_some() => {
            let (params, body) = parameters(body.unwrap_or_default());
            let effect = closure(quote!(|#params|), sequence(body, view)?);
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
                // `{ |photo| .. }` of a modifier from another crate.
                (Some(b), _) if is_punct(b.clone().into_iter().next().as_ref(), '|') => Some(closure_with(b, "")?),
                (Some(b), _) => Some(views(b)?),
            };
            quote!(#out.#f(#(#v,)* #extra))
        }
    })
}

// Names

thread_local! {
    /// The names that `ui!` has bound around the code that is being translated:
    /// those of `ForEach { |note| .. }`, `if let`, `match` and `let`.
    static BOUND: RefCell<Vec<Ident>> = const { RefCell::new(Vec::new()) };
}
/// Translates something in which the names of a pattern can be used.
fn binding<R>(pattern: &TokenStream, f: impl FnOnce() -> R) -> R {
    let before = BOUND.with_borrow(Vec::len);
    bind(pattern);
    let result = f();
    BOUND.with_borrow_mut(|b| b.truncate(before));
    result
}
fn bind(pattern: &TokenStream) {
    let mut names = Vec::new();
    names_of(pattern.clone(), false, &mut names);
    BOUND.with_borrow_mut(|b| b.extend(names));
}
/// The names that a pattern, or the parameters of a closure, bind.
fn names_of(pattern: TokenStream, in_fields: bool, out: &mut Vec<Ident>) {
    let tokens: Vec<T> = pattern.into_iter().collect();
    let mut i = 0;
    while i < tokens.len() {
        let is_colon = |i: usize| is_punct(tokens.get(i), ':');
        match &tokens[i] {
            // The condition of a match arm.
            T::Ident(w) if w == "if" => return,
            T::Ident(w) if ["ref", "mut", "_"].iter().any(|k| w == k) => {}
            T::Ident(name) => {
                let is_path = is_colon(i + 1) && is_colon(i + 2) || i > 0 && is_colon(i - 1) && i > 1 && is_colon(i - 2);
                let is_field = in_fields && is_colon(i + 1);
                let has_parts = matches!(tokens.get(i + 1), Some(T::Group(_)));
                if !is_path && !is_field && !has_parts && !is_type_name(name) {
                    out.push(name.clone());
                }
                // `|index: usize|`
                if !in_fields && is_colon(i + 1) && !is_colon(i + 2) {
                    while i < tokens.len() && !is_punct(tokens.get(i), ',') {
                        i += 1;
                    }
                }
            }
            T::Group(g) => names_of(g.stream(), g.delimiter() == Delimiter::Brace, out),
            _ => {}
        }
        i += 1;
    }
}
/// The patterns of `if let Some(a) = x && let Some(b) = y`.
fn bound_by_condition(condition: &TokenStream) -> TokenStream {
    let mut out = TokenStream::new();
    let mut in_pattern = false;
    for t in condition.clone() {
        match &t {
            T::Ident(i) if i == "let" => in_pattern = true,
            T::Punct(p) if p.as_char() == '=' => in_pattern = false,
            _ if in_pattern => out.extend([t]),
            _ => {}
        }
    }
    out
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

/// A closure whose value counts, unlike that of an action.
fn closure_with(body: TokenStream, default_parameters: &str) -> Result<TokenStream> {
    let (params, body) = parameters(body);
    let params = params.unwrap_or(default_parameters.parse().expect("the defaults are valid"));
    let body = rust(body)?;
    Ok(closure(quote!(|#params|), quote!({ #body })))
}
/// `{ |phase| .bouncy }`
fn animation_closure(body: TokenStream) -> Result<TokenStream> {
    let (params, body) = parameters(body);
    let (params, body) = (params.unwrap_or(quote!(_)), argument(body, Some("Animation"))?);
    Ok(closure(quote!(|#params|), body))
}
/// The tracks of keyframes, one after the other.
fn tracks_closure(body: TokenStream) -> Result<TokenStream> {
    let (params, body) = parameters(body);
    let params = params.unwrap_or(quote!(_));
    let mut p = Parser::new(body);
    let mut tracks = Vec::new();
    while !p.done() {
        if is_punct(p.peek(), ';') || is_punct(p.peek(), ',') { p.at += 1 } else { tracks.push(view(&mut p)?) }
    }
    Ok(closure(quote!(|#params|), quote!(::std::vec![#(#tracks),*])))
}

/// Whether the braces of a view of the app hold views, and not something to do.
fn is_views(ts: TokenStream) -> bool {
    let tokens: Vec<T> = ts.into_iter().collect();
    let Some(first) = ident(tokens.first()) else { return false };
    if ["if", "for", "match"].iter().any(|w| first == w) {
        // Those that depend on something are as those inside.
        let inner = tokens.iter().find_map(|t| match t {
            T::Group(g) if g.delimiter() == Delimiter::Brace => Some(g.stream()),
            _ => None,
        });
        let arm = |ts: TokenStream| ts.into_iter().skip_while(|t| !matches!(t, T::Punct(p) if p.as_char() == '>')).skip(1).collect();
        return inner.is_some_and(|ts| is_views(if first == "match" { arm(ts) } else { ts }));
    }
    if first == "let" {
        let after = tokens.iter().position(|t| is_punct(Some(t), ';')).unwrap_or(tokens.len() - 1) + 1;
        return is_views(tokens[after..].iter().cloned().collect());
    }
    is_type_name(first) && matches!(tokens.get(1), Some(T::Group(_))) && !is_rust_constructor(first)
}
fn view_closure(body: TokenStream) -> Result<TokenStream> {
    let (params, body) = parameters(body);
    let body = binding(&params.to_token_stream(), || views(body))?;
    Ok(closure(quote!(|#params|), body))
}

/// A `move` closure with its own copies of what it mentions, so that several
/// closures can use the same thing and each can run more than once. That goes for
/// the fields of `self`, for `self` as a whole, and for names that `ui!` has bound.
fn closure(bars: TokenStream, body: TokenStream) -> TokenStream {
    // An editor knows what follows `self.` if that is still there.
    if check::in_editor() {
        return quote!(move #bars #body);
    }
    let mut own = Vec::new();
    names_of(bars.clone(), false, &mut own);
    let bound = BOUND.with_borrow(|b| b.iter().filter(|n| !own.contains(n)).map(Ident::to_string).collect());
    let mut used = Used { bound, copies: BTreeMap::new() };
    let body = capture(body, &mut used);
    if used.copies.is_empty() {
        return quote!(move #bars #body);
    }
    let (locals, sources): (Vec<Ident>, Vec<TokenStream>) = used.copies.into_values().unzip();
    // Where it is used is where Rust says that it is gone, if it is.
    let copies = locals.iter().zip(&sources).map(|(l, s)| quote_spanned!(Span::call_site().located_at(l.span())=> let #l = ::core::clone::Clone::clone(&#s);));
    quote!({
        #(#copies)*
        #[allow(unused_variables)]
        move #bars {
            #(let #locals = ::core::clone::Clone::clone(&#locals);)*
            #body
        }
    })
}
/// What a closure mentions.
struct Used {
    /// The names that it may copy.
    bound: BTreeSet<String>,
    /// The names of the copies, and what they are made of.
    copies: BTreeMap<String, (Ident, TokenStream)>,
}

fn capture(ts: TokenStream, used: &mut Used) -> TokenStream {
    let tokens: Vec<T> = ts.into_iter().collect();
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        // `.name` and `path::name` are something else.
        let is_part = i > 0 && is_punct(tokens.get(i - 1), '.') && !(i > 1 && is_punct(tokens.get(i - 2), '.'))
            || i > 1 && is_punct(tokens.get(i - 1), ':') && is_punct(tokens.get(i - 2), ':');
        match &tokens[i] {
            T::Ident(this) if this == "self" => {
                let field = ident(tokens.get(i + 2)).filter(|_| is_punct(tokens.get(i + 1), '.'));
                let is_call = matches!(tokens.get(i + 3), Some(T::Group(g)) if g.delimiter() == Delimiter::Parenthesis);
                let (copy, source) = match field.filter(|_| !is_call) {
                    Some(name) => {
                        i += 2;
                        (format_ident!("__self_{}", name, span = name.span()), quote!(self.#name))
                    }
                    None => (format_ident!("__self", span = this.span()), quote!(self)),
                };
                used.copies.entry(copy.to_string()).or_insert_with(|| (copy.clone(), source));
                out.push(T::Ident(copy));
            }
            T::Ident(name) if !is_part && used.bound.contains(&name.to_string()) => {
                // Only the part of it that is used, as another may be gone.
                let field = tokens.get(i + 2).filter(|_| is_punct(tokens.get(i + 1), '.')).filter(|t| match t {
                    T::Ident(_) => !matches!(tokens.get(i + 3), Some(T::Group(g)) if g.delimiter() == Delimiter::Parenthesis),
                    T::Literal(l) => l.to_string().bytes().all(|b| b.is_ascii_digit()),
                    _ => false,
                });
                let (copy, source) = match field {
                    Some(field) => {
                        i += 2;
                        (format_ident!("__{}_{}", name, field.to_string(), span = name.span()), quote!(#name.#field))
                    }
                    None => (name.clone(), quote!(#name)),
                };
                used.copies.entry(copy.to_string()).or_insert_with(|| (copy.clone(), source));
                out.push(T::Ident(copy));
            }
            T::Group(g) => out.push(regroup(g, capture(g.stream(), used))),
            t => out.push(t.clone()),
        }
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
pub fn argument(ts: TokenStream, dot: Option<&'static str>) -> Result<TokenStream> {
    let tokens: Vec<T> = ts.clone().into_iter().collect();
    match (tokens.first(), tokens.get(1)) {
        (Some(T::Punct(p)), Some(T::Ident(name))) if p.as_char() == '.' => {
            let Some(ty) = dot else {
                return Err(Error::new(
                    p.span(),
                    format!("cannot tell which type `.{name}` belongs to here; write it in full, such as `Type::{}`", snake(&name.to_string()).to_uppercase()),
                ));
            };
            // `.linearGradient(colors: ..)`, as `LinearGradient(colors: ..)`
            let gradient = match name.to_string().as_str() {
                "linearGradient" => Some("LinearGradient"),
                "radialGradient" => Some("RadialGradient"),
                "angularGradient" => Some("AngularGradient"),
                _ => None,
            };
            if let Some(gradient) = gradient.filter(|_| ty == "Color") {
                let mut p = Parser { tokens: tokens.clone(), at: 1 };
                p.tokens[1] = T::Ident(Ident::new(gradient, name.span()));
                return view(&mut p);
            }
            // Materials go where colours do.
            let ty = if ty == "Color" && name.to_string().ends_with("Material") { "Material" } else { ty };
            let ty = Ident::new(ty, name.span());
            let mut p = Parser { tokens: tokens.clone(), at: 2 };
            let args = p.group(Delimiter::Parenthesis);
            let head = member(ty.to_token_stream(), name, args)?;
            let mut head = lighter(&mut p, head);
            // `.bounce.down`, whose parts are properties in Swift.
            while ty == "SymbolEffect"
                && is_punct(p.peek(), '.')
                && let Some(part) = ident(p.look(1)).map(renamed)
            {
                p.at += 2;
                head = quote!(#head.#part());
            }
            let mut rest = Parser::new(p.tokens[p.at.min(p.tokens.len())..].iter().cloned().collect());
            let value = postfix(&mut rest, head)?;
            let tail = rust(rest.tokens[rest.at.min(rest.tokens.len())..].iter().cloned().collect())?;
            Ok(quote!(#value #tail))
        }
        // An editor is about to show what `.` can be.
        (Some(T::Punct(p)), None) if p.as_char() == '.' && check::in_editor() => {
            let ty = dot.map(|ty| Ident::new(ty, p.span()));
            Ok(quote!(#ty::))
        }
        (Some(T::Literal(l)), _) => {
            let head = interpolate(l, dot == Some(TEXT) && tokens.len() == 1)?;
            let tail = rust(tokens[1..].iter().cloned().collect())?;
            Ok(quote!(#head #tail))
        }
        // `[.blue, .red]`
        (Some(T::Group(g)), None) if g.delimiter() == Delimiter::Bracket => {
            let items = arguments(g.stream()).into_iter().map(|a| argument(a.value, dot)).collect::<Result<Vec<_>>>()?;
            // `.redacted(reason: [])`
            if dot == Some("RedactionReasons") {
                return Ok(quote!(<RedactionReasons as ::core::iter::FromIterator<RedactionReasons>>::from_iter([#(#items),*])));
            }
            Ok(quote!([#(#items),*]))
        }
        // `if x { .blue } else { .red }`
        (Some(T::Ident(i)), _) if i == "if" => branches(tokens, dot),
        (Some(T::Ident(i)), Some(T::Group(g))) if is_type_name(i) && !is_rust_constructor(i) && !has_fields(g) && !is_bare_layout(i, g) => {
            let mut p = Parser { tokens, at: 0 };
            let v = view(&mut p)?;
            if p.done() { Ok(v) } else { rust(ts) }
        }
        _ => rust(ts),
    }
}

/// Resolves every `.name` in an expression such as a range.
fn names_in(ts: TokenStream, ty: &str) -> TokenStream {
    let tokens: Vec<T> = ts.into_iter().collect();
    let mut out = TokenStream::new();
    for (i, t) in tokens.iter().enumerate() {
        match t {
            // The dot of a name, and not one of a range.
            T::Punct(p) if p.as_char() == '.' && ident(tokens.get(i + 1)).is_some() => {}
            T::Ident(name) if i > 0 && is_punct(tokens.get(i - 1), '.') => {
                let (ty, name) = (Ident::new(ty, name.span()), Ident::new(&snake(&name.to_string()).to_uppercase(), name.span()));
                out.extend(quote!(#ty::#name));
            }
            t => out.extend([t.clone()]),
        }
    }
    out
}

/// Whether braces hold the fields of a struct rather than views.
fn has_fields(g: &Group) -> bool {
    let tokens: Vec<T> = g.stream().into_iter().take(3).collect();
    g.delimiter() == Delimiter::Brace && ident(tokens.first()).is_some() && is_punct(tokens.get(1), ':') && !is_punct(tokens.get(2), ':')
}

/// `AnyLayout(Diagonal {})`: a struct without fields.
fn is_bare_layout(i: &Ident, g: &Group) -> bool {
    g.delimiter() == Delimiter::Brace && g.stream().is_empty() && !check::is_known(&i.to_string())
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
                // Mostly plain Rust, but also `{Image(systemName: \"star\")}`.
                values.push(argument(respan(value, l.span()), None)?);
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
        return Ok(quote_spanned!(l.span()=> ::rustui::resource::LocalizedStringResource::interpolated(#key, {
            #[allow(unused_imports)]
            use ::rustui::resource::{NumberArgument, ResourceArgument, TextArgument};
            ::std::vec![#({
                #[allow(unused_parens)]
                let value = &(#values);
                (&&&::rustui::resource::Interpolated(value)).argument(::std::format!(#specs, value))
            }),*]
        })));
    }
    let format = syn::LitStr::new(&format, l.span());
    Ok(quote_spanned!(l.span()=> ::std::format!(#format #(, #values)*)))
}
/// Separates `:.2` from the expression before it, ignoring `::`.
fn split_spec(code: &str) -> (&str, &str) {
    let b = code.as_bytes();
    // `{Image(systemName: "star")}` has none.
    let (mut depth, mut quoted) = (0, false);
    let outside: Vec<bool> = b
        .iter()
        .map(|c| {
            quoted ^= *c == b'"';
            depth += i32::from(!quoted && b"([{".contains(c)) - i32::from(!quoted && b")]}".contains(c));
            depth == 0 && !quoted
        })
        .collect();
    let at = (0..b.len()).rev().find(|&i| outside[i] && b[i] == b':' && b.get(i + 1) != Some(&b':') && (i == 0 || b[i - 1] != b':'));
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
                        // `completion: { .. }`
                        if p.word("completion") && is_punct(p.look(1), ':') {
                            p.at += 2;
                            let done = action(brace(&mut p, "what to do at the end")?.stream(), "")?;
                            out.extend(quote!(with_animation_completion(#(#args),*, || { #body }, #done)));
                        } else {
                            out.extend(quote!(#f(#(#args),*, || { #body })));
                        }
                    }
                    None => out.extend(quote!(#f(#(#args),*))),
                }
            }
            T::Ident(i) if is_punct(p.peek(), '.') => match static_member(i, &mut p)? {
                // `Color.red.ignoresSafeArea()`
                Some(ts) => out.extend(postfix(&mut p, ts)?),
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
