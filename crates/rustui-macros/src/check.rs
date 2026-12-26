//! Finds mistakes in `ui!` and says how to fix them.
//!
//! A mistake must not hide the rest of the code, from the compiler or from an
//! editor that completes names. So each is either put right and reported on
//! the side, or takes the place of the one expression that it spoils: Rust
//! accepts an error as a value of any type and complains about nothing more.

use crate::builder::{Arg, ident, is_punct, is_setter, snake};
use proc_macro2::{Ident, Span, TokenStream, TokenTree as T};
use quote::quote_spanned;
use std::cell::RefCell;
use std::sync::OnceLock;
use syn::Error;

/// How the views and modifiers of RustUI are written. `_` has no label, and
/// all are optional. Rust checks the rest: types, and what is missing. A view
/// that is not here is one of the app, whose fields are its labels. What has
/// no parentheses takes anything.
#[rustfmt::skip]
const KNOWN: &[&str] = &[
    // Views
    "AngularGradient(colors:center:startAngle:endAngle:angle:)", "AnyLayout(_:)", "AnyView(_:)", "AsyncImage(url:request:scale:transaction:)", "Button(_:systemImage:image:role:action:)",
    "Canvas(_:)", "Capsule()", "Chart", "Circle()", "Color(_:red:green:blue:opacity:)", "ColorPicker(_:selection:supportsOpacity:)",
    "ContentUnavailableView(_:systemImage:image:description:)", "ControlGroup()", "Coordinate(latitude:longitude:)", "CubicKeyframe(_:duration:)", "Date(_:_:_:)",
    "DatePicker(_:selection:in:displayedComponents:)", "DisclosureGroup(_:isExpanded:)", "Divider()", "DragGesture(minimumDistance:coordinateSpace:)", "EditButton()",
    "EdgeInsets(top:leading:bottom:trailing:)", "Ellipse()", "ForEach(_:id:)", "Form()", "Gauge(value:in:)", "GeometryReader()",
    "GlassEffectContainer(spacing:)", "Gradient", "Grid(alignment:horizontalSpacing:verticalSpacing:)", "GridItem(_:)", "GridRow(alignment:)", "Group()", "GroupBox(_:)",
    "HStack(alignment:spacing:)", "Image", "KeyframeAnimator(initialValue:trigger:repeating:)", "KeyframeTrack(_:)", "Label(_:systemImage:image:)",
    "LabeledContent(_:value:)", "LazyHGrid(rows:alignment:spacing:)", "LazyHStack(alignment:spacing:pinnedViews:)", "LazyVGrid(columns:alignment:spacing:)",
    "LazyVStack(alignment:spacing:pinnedViews:)", "LinearGradient(colors:startPoint:endPoint:)", "LinearKeyframe(_:duration:)", "Link(_:destination:)",
    "Locale(_:identifier:)", "LocalizedStringResource(_:)", "List(_:id:children:selection:)", "LongPressGesture(minimumDuration:maximumDistance:)", "MagnifyGesture(minimumScaleDelta:)",
    "Menu(_:systemImage:image:)", "MoveKeyframe(_:)", "NavigationLink(_:value:)", "NavigationSplitView(columnVisibility:preferredCompactColumn:)", "NavigationStack(path:)", "Path(_:)", "PhaseAnimator(_:trigger:)", "PhotosPicker(_:selection:maxSelectionCount:matching:)",
    "Picker(_:selection:options:)", "ProgressView(_:value:total:)", "RadialGradient(colors:center:startRadius:endRadius:)", "Rectangle()",
    "RotateGesture(minimumAngleDelta:)", "RoundedRectangle(cornerRadius:)", "ScrollView(_:showsIndicators:)", "ScrollViewReader()",
    "Section(_:isExpanded:footer:)", "SecureField(_:text:)", "ShareLink(_:item:items:)", "Slider(value:in:step:onEditingChanged:)", "Spacer(minLength:)",
    "SpatialTapGesture(count:coordinateSpace:)", "SpringKeyframe(_:duration:spring:)",
    "Stepper(_:value:in:step:onIncrement:onDecrement:onEditingChanged:)", "StrokeStyle(lineWidth:lineCap:lineJoin:miterLimit:dash:dashPhase:)",
    "Tab(_:systemImage:image:value:role:)", "TabView(selection:)", "TapGesture(count:)", "Text", "TextEditor(text:)", "TextField(_:text:value:format:prompt:axis:)",
    "TimelineView(_:)", "Toggle(_:isOn:)", "ToolbarItem(placement:)", "ToolbarSpacer(_:placement:)",
    "UnevenRoundedRectangle(topLeadingRadius:bottomLeadingRadius:bottomTrailingRadius:topTrailingRadius:)", "VStack(alignment:spacing:)",
    "ViewThatFits(in:)", "ZStack(alignment:)", "ZoomView(in:)",
    // Of charts, which name all they have.
    "AreaMark", "AttributedString(_:markdown:)", "BarMark", "LineMark", "LineStyle(pattern:color:)", "OutlineGroup(_:children:)", "PointMark", "RuleMark", "SectorMark", "UrlRequest(url:cachePolicy:timeout:)",
    // Constants with arguments
    "Animation.bouncy(duration:)", "Animation.easeIn(duration:)", "Animation.easeInOut(duration:)", "Animation.easeOut(duration:)",
    "Animation.linear(duration:)", "Animation.smooth(duration:)", "Animation.snappy(duration:)",
    "Animation.spring(response:dampingFraction:duration:bounce:)", "Font.custom(_:size:fixedSize:relativeTo:)", "Font.system(_:size:weight:design:)", "ButtonBorderShape.roundedRectangle(radius:)", "GlassOutline.rect(cornerRadius:)", "GridItem.adaptive(minimum:)", "GridItem.fixed(_:)",
    "Transition.asymmetric(insertion:removal:)", "Transition.move(edge:)", "Transition.offset(x:y:)", "Transition.push(from:)",
    "Transition.scale(scale:anchor:)",
    // Modifiers
    ".accessibilityAction(_:named:)", ".accessibilityAddTraits(_:)", ".accessibilityElement(children:)", ".accessibilityFocused(_:equals:)",
    ".accessibilityHidden(_:)", ".accessibilityHint(_:)", ".accessibilityIdentifier(_:)", ".accessibilityLabel(_:)", ".accessibilityRemoveTraits(_:)",
    ".accessibilitySortPriority(_:)", ".accessibilityValue(_:)", ".alert(_:isPresented:message:buttons:)", ".allowsHitTesting(_:)",
    ".animation(_:value:)", ".aspectRatio(_:contentMode:)", ".background(_:alignment:in:)", ".badge(_:)", ".blendMode(_:)", ".blur(radius:)", ".bold()",
    ".border(_:width:)", ".brightness(_:)", ".buttonBorderShape(_:)", ".buttonRepeatBehavior(_:)", ".buttonStyle(_:)", ".clipShape(_:)", ".clipped()", ".colorInvert()", ".colorMultiply(_:)",
    ".compositingGroup()", ".confirmationDialog(_:isPresented:titleVisibility:)", ".containerRelativeFrame(_:count:span:spacing:)", ".contentMargins(_:_:)",
    ".contentShape(_:)", ".contentTransition(_:)", ".contextMenu()", ".contrast(_:)", ".controlSize(_:)", ".defaultScrollAnchor(_:)", ".disabled(_:)", ".draggable(_:)", ".dropDestination(for:)",
    ".dynamicTypeSize(_:)", ".fileExporter(isPresented:item:contentType:defaultFilename:)", ".fileImporter(isPresented:allowedContentTypes:allowsMultipleSelection:)", ".fixedSize(horizontal:vertical:)", ".focused(_:equals:)", ".fontWeight(_:)",
    ".foregroundStyle(_:by:)", ".font(_:)", ".fontDesign(_:)", ".fontWidth(_:)", ".frame(minWidth:idealWidth:maxWidth:width:minHeight:idealHeight:maxHeight:height:alignment:)", ".fullScreenCover(isPresented:item:onDismiss:)",
    ".gesture(_:)", ".glassEffect(_:in:)", ".glassEffectID(_:in:)", ".grayscale(_:)", ".gridCellAnchor(_:)", ".gridCellColumns(_:)",
    ".gridColumnAlignment(_:)", ".highPriorityGesture(_:)", ".hoverEffect(_:)", ".hueRotation(_:)", ".id(_:)", ".ignoresSafeArea(_:edges:)", ".imageScale(_:)", ".interactiveDismissDisabled(_:)",
    ".interpolation(_:)", ".italic()", ".keyboardShortcut(_:modifiers:)", ".keyboardType(_:)", ".keyframeAnimator(initialValue:trigger:repeating:)", ".labelStyle(_:)", ".layoutPriority(_:)", ".lineLimit(_:reservesSpace:)",
    ".listRowBackground(_:)", ".listRowInsets(_:)", ".listRowSeparator(_:edges:)", ".listRowSpacing(_:)", ".listSectionSpacing(_:)", ".listStyle(_:)", ".mapStyle(_:)", ".mask(_:alignment:)",
    ".matchedGeometryEffect(id:in:properties:anchor:isSource:)", ".matchedTransitionSource(id:in:)", ".menuOrder(_:)", ".multilineTextAlignment(_:)",
    ".navigationBarTitleDisplayMode(_:)", ".navigationDestination(for:isPresented:item:)", ".navigationSplitViewColumnWidth(_:min:ideal:max:)",
    ".navigationSplitViewStyle(_:)", ".navigationSubtitle(_:)", ".navigationTitle(_:)", ".navigationTransition(_:)",
    ".offset(x:y:)", ".onAppear()", ".onGeometryChange(for:of:)", ".onHover()", ".onNotificationResponse()", ".onScrollGeometryChange(for:of:)", ".onScrollPhaseChange()", ".onChange(_:of:)", ".onDisappear()", ".onOpenURL()", ".onLongPressGesture(minimumDuration:maximumDistance:)", ".onSubmit()", ".onTapGesture(count:)",
    ".opacity(_:)", ".overlay(_:alignment:)", ".padding(_:_:)", ".phaseAnimator(_:trigger:)", ".photosPicker(isPresented:selection:maxSelectionCount:matching:)", ".pickerStyle(_:)", ".popover(isPresented:)",
    ".position(x:y:by:)", ".preferredColorScheme(_:)", ".presentationBackground(_:)", ".presentationCornerRadius(_:)", ".presentationDetents(_:selection:)", ".presentationDragIndicator(_:)",
    ".privacySensitive()", ".quickLookPreview(_:)", ".redacted(reason:)", ".refreshable()", ".renderingMode(_:)", ".rotation3DEffect(_:axis:anchor:anchorZ:perspective:)", ".rotationEffect(_:anchor:)", ".safeAreaInset(edge:alignment:spacing:)", ".safeAreaPadding(_:_:)",
    ".saturation(_:)", ".scaleEffect(_:x:y:anchor:)", ".scaledToFill()", ".scaledToFit()", ".scrollClipDisabled(_:)", ".scrollContentBackground(_:)", ".scrollDisabled(_:)", ".scrollDismissesKeyboard(_:)", ".scrollIndicators(_:)", ".scrollPosition(_:id:anchor:)",
    ".scrollTargetBehavior(_:)", ".searchScopes(_:activation:)", ".searchable(text:isPresented:prompt:)", ".sensoryFeedback(_:trigger:)", ".shadow(color:radius:x:y:)",
    ".sheet(isPresented:item:onDismiss:)", ".simultaneousGesture(_:)", ".strikethrough(_:pattern:color:)", ".submitLabel(_:)", ".swipeActions(edge:allowsFullSwipe:)", ".symbolEffect(_:value:isActive:)",
    ".tabItem(_:systemImage:)", ".tabViewStyle(_:)", ".tag(_:)", ".task(id:)", ".textContentType(_:)", ".textFieldStyle(_:)",
    ".textInputAutocapitalization(_:)", ".tint(_:)", ".toggleStyle(_:)", ".toolbarBackground(_:for:)", ".toolbarBackgroundVisibility(_:for:)", ".toolbarColorScheme(_:for:)", ".toolbarTitleMenu()", ".transition(_:)", ".underline(_:pattern:color:)", ".unredacted()", ".zIndex(_:)",
];

/// Those that do nothing without braces.
const CONTAINERS: &[&str] = &[
    "ControlGroup",
    "ForEach",
    "Form",
    "GeometryReader",
    "GlassEffectContainer",
    "Grid",
    "GridRow",
    "Group",
    "HStack",
    "LazyHGrid",
    "LazyHStack",
    "LazyVGrid",
    "LazyVStack",
    "NavigationSplitView",
    "NavigationStack",
    "ScrollView",
    "ScrollViewReader",
    "Section",
    "TabView",
    "ToolbarItem",
    "VStack",
    "ViewThatFits",
    "ZStack",
];

// Reporting

thread_local! {
    static FOUND: RefCell<Vec<Error>> = const { RefCell::new(Vec::new()) };
}
/// For a mistake that has been put right.
pub fn report(span: Span, message: impl std::fmt::Display) {
    FOUND.with_borrow_mut(|f| f.push(Error::new(span, message)));
}
pub fn report_error(e: Error) {
    FOUND.with_borrow_mut(|f| f.push(e));
}
/// What was reported, as statements.
pub fn reported() -> TokenStream {
    FOUND.take().iter().map(Error::to_compile_error).collect()
}
/// What was reported, next to an item. In an expression of its own, because
/// after a wrong item Rust does not look for other names that do not exist.
pub fn beside(e: Option<Error>) -> TokenStream {
    let all = FOUND.take().into_iter().chain(e).map(wrong);
    all.map(|e| quote::quote!(const _: () = #e;)).collect()
}
/// An expression that is nothing but a mistake.
pub fn wrong(e: Error) -> TokenStream {
    let all = e.into_iter().map(|e| {
        let (span, message) = (e.span(), e.to_string());
        quote_spanned!(span=> ::core::compile_error!(#message))
    });
    // Usually there is one.
    all.reduce(|a, b| quote_spanned!(Span::call_site()=> { #a; #b })).unwrap_or_default()
}

// Names

/// The closest of `names`, if `name` looks like a mistyped version of it.
pub fn nearest<'a>(name: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let plain = |s: &str| s.replace('_', "").to_lowercase();
    let name = plain(name);
    let far = |n: &&str| distance(&name, &plain(n));
    names.into_iter().map(|n| (far(&n), n)).filter(|(d, n)| *d <= (n.len().min(name.len()) / 3).min(3)).min_by_key(|(d, _)| *d).map(|(_, n)| n)
}
/// How many letters have to be added, removed, replaced or swapped.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut d = (rows[i - 1][j] + 1).min(row[j - 1] + 1).min(rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            row.push(d);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// How a view is written, or a modifier, whose name starts with a dot.
fn known(callee: &str) -> Option<&'static str> {
    let name = |k: &str| k.split('(').next().is_some_and(|n| n == callee || n.strip_prefix('.').is_some_and(|n| snake(n) == callee));
    KNOWN.iter().find(|k| name(k)).copied()
}
pub fn is_known(callee: &str) -> bool {
    known(callee).is_some()
}
/// The modifier that a name that is not one was meant to be.
pub fn meant(modifier: &str) -> Option<&'static str> {
    nearest(modifier, KNOWN.iter().filter_map(|k| k.strip_prefix('.')?.split('(').next()))
}
pub fn needs_braces(view: &str) -> bool {
    CONTAINERS.contains(&view)
}

// Arguments

/// Puts right how the arguments of something known are written.
pub fn arguments(callee: &str, args: Vec<Arg>) -> Vec<Arg> {
    let Some((name, labels)) = known(callee).and_then(|k| Some((k, k.split_once('(')?.1))) else { return args };
    let labels: Vec<&str> = labels.trim_end_matches(')').split_terminator(':').collect();
    // As in plain Rust, `.offset(4, 8)` is fine, unless methods set them all.
    let plain = args.iter().all(|a| a.label.is_none()) && labels.iter().any(|l| name.starts_with('.') || !is_setter(callee, &snake(l)));
    let call = Call { name, labels, plain };
    let mut out: Vec<Arg> = Vec::new();
    for a in args {
        call.add(a, &mut out);
    }
    for (i, a) in out.iter().enumerate() {
        // `for: .navigationBar, .tabBar` names several bars.
        if name.starts_with(".toolbar") && a.label.is_none() && i > 1 {
            continue;
        }
        let at = call.place(a);
        if let Some(after) = out[..i].iter().find(|b| call.place(b) > at) {
            let what = a.label.as_ref().map_or("the value without a label".into(), |l| format!("`{l}:`"));
            let than = after.label.as_ref().map_or("the value without a label".into(), |l| format!("`{l}:`"));
            report(a.span(), format!("{what} goes before {than}, as in `{name}`"));
            out.sort_by_key(|a| call.place(a));
            break;
        }
    }
    out
}

struct Call {
    name: &'static str,
    labels: Vec<&'static str>,
    /// Whether values may come without their labels.
    plain: bool,
}
impl Call {
    fn short(&self) -> &str {
        self.name.split('(').next().unwrap_or_default()
    }
    fn has(&self, label: &str) -> bool {
        self.labels.iter().any(|l| snake(l) == snake(label))
    }
    fn nearest(&self, label: &str) -> Option<&'static str> {
        nearest(label, self.labels.iter().copied().filter(|l| *l != "_"))
    }
    fn place(&self, a: &Arg) -> usize {
        let label = a.label.as_ref().map_or("_".into(), |l| snake(&l.to_string()));
        self.labels.iter().position(|l| snake(l) == label).unwrap_or(usize::MAX)
    }

    fn add(&self, mut a: Arg, out: &mut Vec<Arg>) {
        let tokens: Vec<T> = a.value.clone().into_iter().collect();
        // `spacing 16` and `spacing = 16`
        if a.label.is_none()
            && let Some(word) = ident(tokens.first())
            && let Some(label) = self.nearest(&word.to_string())
            && let Some(skip) = missing_colon(&tokens, self.has("_"))
        {
            let rest: TokenStream = tokens[skip..].iter().cloned().collect();
            report(word.span(), format!("`{word}` needs a colon: `{label}: {}`", sample(&rest)));
            return self.add(Arg { label: Some(Ident::new(label, word.span())), value: rest }, out);
        }
        // `alignment: .leading spacing: 8`
        let label_at = |i: usize| {
            let single = is_punct(tokens.get(i + 1), ':') && !is_punct(tokens.get(i + 2), ':');
            ident(tokens.get(i)).filter(|l| single && self.has(&l.to_string()) && !matches!(&tokens[i - 1], T::Punct(_)))
        };
        if let Some((i, next)) = (1..tokens.len()).find_map(|i| Some((i, label_at(i)?))) {
            report(next.span(), format!("a comma is missing before `{next}:`"));
            a.value = tokens[..i].iter().cloned().collect();
            self.add(a, out);
            return self.add(Arg { label: Some(next.clone()), value: tokens[i + 2..].iter().cloned().collect() }, out);
        }
        match a.label.clone() {
            Some(l) if a.value.is_empty() => {
                let e = Error::new(l.span(), format!("`{l}:` needs a value"));
                a.value = wrong(e);
            }
            // `isOn: true`
            Some(l) if ["isOn", "isPresented", "selection", "text"].iter().any(|b| l == b) && self.has(&l.to_string()) => {
                let is_fixed = matches!(&tokens[..], [T::Literal(_)]) || matches!(&tokens[..], [T::Ident(i)] if i == "true" || i == "false");
                if is_fixed {
                    let e = Error::new_spanned(&a.value, format!("`{l}:` needs a binding, such as `$name`, so that it can change"));
                    a.value = wrong(e);
                }
            }
            _ => {}
        }
        match a.label.clone() {
            Some(l) if self.has(&l.to_string()) => {
                if out.iter().any(|o| o.label.as_ref().is_some_and(|o| *o == l)) {
                    return report(l.span(), format!("`{l}:` is here twice"));
                }
            }
            Some(l) => match self.nearest(&l.to_string()) {
                Some(meant) => {
                    report(l.span(), format!("`{}` has no `{l}:`; did you mean `{meant}:`?", self.short()));
                    a.label = Some(Ident::new(meant, l.span()));
                }
                None if self.has("_") && !out.iter().any(|o| o.label.is_none()) => {
                    report(l.span(), format!("this value has no label; write `{}({})`", self.short(), sample(&a.value)));
                    a.label = None;
                }
                None => return self.misplaced(l.span(), format!("`{}` has no `{l}:`; it is written `{}`", self.short(), self.name), out),
            },
            None if self.has("_") || self.plain => {}
            None if self.labels.is_empty() => {
                return report(a.span(), format!("`{}` takes nothing in parentheses", self.short()));
            }
            None => {
                return self.misplaced(a.span(), format!("this value needs a label, as in `{}`", self.name), out);
            }
        }
        out.push(a);
    }

    /// Lets a mistake stand for an argument that is still missing.
    fn misplaced(&self, span: Span, message: String, out: &mut Vec<Arg>) {
        let free = |l: &&&str| **l != "_" && !out.iter().any(|o| o.label.as_ref().is_some_and(|o| snake(&o.to_string()) == snake(l)));
        match self.labels.iter().find(free) {
            Some(l) => out.push(Arg { label: Some(Ident::new(l, span)), value: wrong(Error::new(span, message)) }),
            None => report(span, message),
        }
    }
}

/// Where the value starts if a word before it can only be a label.
fn missing_colon(tokens: &[T], takes_any: bool) -> Option<usize> {
    match tokens.get(1)? {
        // `alignment .leading`
        T::Punct(p) if p.as_char() == '.' => (!takes_any).then_some(1),
        T::Literal(_) => Some(1),
        T::Ident(i) if i != "as" => Some(1),
        T::Punct(p) if p.as_char() == '$' => Some(1),
        T::Punct(p) if p.as_char() == '=' && !is_punct(tokens.get(2), '=') => Some(2),
        _ => None,
    }
}

/// A value for a message, if it is short enough.
fn sample(value: &TokenStream) -> String {
    let mut out = String::new();
    for t in value.clone() {
        let glued = out.is_empty() || matches!(&t, T::Punct(_) | T::Group(_)) || out.ends_with(['.', '$', ':']);
        out += if glued { "" } else { " " };
        out += &t.to_string();
    }
    if out.len() <= 30 { out } else { "..".into() }
}

// Fields

/// The attributes of the fields of a view.
const WRAPPERS: &[&str] = &[
    "state",
    "state_object",
    "binding",
    "environment",
    "namespace",
    "gesture_state",
    "scaled_metric",
    "focus_state",
    "accessibility_focus_state",
    "app_storage",
    "scene_storage",
    "animatable_ignored",
];

/// Puts right the name of an attribute such as `#[stat(0)]`.
pub fn wrappers(field: &mut syn::Field) {
    for a in &mut field.attrs {
        let Some(name) = a.path().get_ident().cloned().filter(|n| !WRAPPERS.iter().any(|w| n == w)) else { continue };
        if let Some(meant) = nearest(&name.to_string(), WRAPPERS.iter().copied()) {
            report(name.span(), format!("there is no `#[{name}]`; did you mean `#[{meant}]`?"));
            let path = Ident::new(meant, name.span()).into();
            match &mut a.meta {
                syn::Meta::Path(p) => *p = path,
                syn::Meta::List(l) => l.path = path,
                syn::Meta::NameValue(v) => v.path = path,
            }
        }
    }
}

/// The struct after `#[view]` and the like.
pub fn a_struct(attribute: &str, item: &TokenStream) -> syn::Result<syn::ItemStruct> {
    syn::parse2(item.clone()).map_err(|e| match syn::parse2::<syn::Item>(item.clone()) {
        Ok(_) => Error::new(Span::call_site(), format!("#[{attribute}] goes on a struct")),
        Err(_) => e,
    })
}

/// What `ui!` needs to check the labels in `Card(title: "a", count: 2)`.
pub fn labels(name: &Ident, generics: &syn::Generics, params: &[&Ident]) -> TokenStream {
    if params.is_empty() {
        return TokenStream::new();
    }
    let all = quote::format_ident!("{name}Labels");
    let places = 0..params.len();
    let (impl_generics, ty_generics, bounds) = generics.split_for_impl();
    quote::quote! {
        #[doc(hidden)]
        #[allow(non_camel_case_types, dead_code)]
        pub struct #all { #(pub #params: ::rustui::view::Place<#places>),* }
        impl #impl_generics ::rustui::view::Labelled for #name #ty_generics #bounds {
            type Labels = #all;
        }
    }
}

// Statements

/// Where the braces after a condition should have been: at a word that cannot
/// go on with what is before it.
pub fn missing_brace(tokens: &[T]) -> Option<usize> {
    const WORDS: &[&str] = &["let", "as", "in", "mut", "ref", "move", "if", "else", "match", "return", "break", "unsafe", "async", "dyn", "impl", "await"];
    let is_word = |i: &Ident| WORDS.iter().any(|w| i == w);
    (1..tokens.len()).find(|&i| {
        let ends = match &tokens[i - 1] {
            T::Ident(before) => !is_word(before),
            T::Literal(_) | T::Group(_) => true,
            T::Punct(_) => false,
        };
        ends && matches!(&tokens[i], T::Ident(next) if !is_word(next))
    })
}

/// Whether this runs for rust-analyzer, which wants to know the type of what is
/// before the cursor and not whether the code is right.
pub fn in_editor() -> bool {
    static EDITOR: OnceLock<bool> = OnceLock::new();
    *EDITOR.get_or_init(|| {
        let program = std::env::current_exe().unwrap_or_default();
        program.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rust-analyzer"))
    })
}

/// Whether rust-analyzer is completing this word. It looks for the word as it
/// was written.
pub fn is_completed(word: &Ident) -> bool {
    in_editor() && word.to_string().contains("raCompletionMarker")
}

/// The line that something is on, while a compiler runs this.
pub fn line(span: Span) -> Option<usize> {
    proc_macro::is_available().then(|| span.unwrap().line())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_mistakes_are_recognised() {
        let names = ["spacing", "alignment", "minWidth", "maxWidth", "width"];
        let near = |n: &str| nearest(n, names);
        assert_eq!(near("spacng"), Some("spacing"));
        assert_eq!(near("Alignement"), Some("alignment"));
        assert_eq!(near("widht"), Some("width"));
        assert_eq!(near("maxwidth"), Some("maxWidth"));
        assert_eq!(near("title"), None);
        assert_eq!(near("x"), None);
        assert_eq!(meant("foreground_styel"), Some("foregroundStyle"));
        assert_eq!(meant("card"), None);
    }
}
