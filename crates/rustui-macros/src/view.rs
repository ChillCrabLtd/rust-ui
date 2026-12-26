use crate::check;
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Expr, Fields, Result, Type, spanned::Spanned};

enum Kind {
    Plain,
    State(Option<Box<Expr>>),
    StateObject(Option<Box<Expr>>),
    Binding,
    /// With its first value, and the animation back to it.
    GestureState(Box<Expr>, Option<Box<Expr>>),
    Namespace,
    /// With its size for the usual text size, and the font it grows with.
    Scaled(Box<Expr>, TokenStream),
    /// Kept by the app or by its window, with the key and a default.
    Stored(syn::Ident, Box<Expr>, Option<Box<Expr>>),
    /// With the key, for values that have one.
    Environment(Option<syn::Path>),
}

pub fn expand(attribute: TokenStream, item: TokenStream) -> Result<TokenStream> {
    if let Ok(item) = syn::parse2::<syn::ItemImpl>(item.clone()) {
        return represent(item);
    }
    let animatable = attribute.to_string() == "animatable";
    let mut item = check::a_struct("view", &item)?;
    let named = match std::mem::replace(&mut item.fields, Fields::Unit) {
        Fields::Named(n) => n.named,
        Fields::Unit => Default::default(),
        f @ Fields::Unnamed(_) => return Err(syn::Error::new(f.span(), "#[view] needs fields with names, as in `struct Card { title: String }`")),
    };
    let mut fields = Vec::new();
    let mut params = Vec::new();
    let mut conversions = Vec::new();
    let mut states = Vec::new();
    let mut objects = Vec::new();
    let mut values = Vec::new();
    let mut binds = Vec::new();
    let mut labels = Vec::new();
    let mut shown = Vec::new();
    if animatable {
        binds.push(quote!(*self = cx.animated(&*self);));
    }
    // State is not an input: it belongs to the view, whatever the parent does.
    let mut inputs = Vec::new();
    let names: Vec<syn::Ident> = named.iter().filter_map(|f| f.ident.clone()).collect();
    for mut f in named {
        check::wrappers(&mut f);
        let kind = take_kind(&mut f).unwrap_or_else(|e| {
            check::report_error(e);
            Kind::Plain
        });
        let (name, ty) = (f.ident.clone().expect("fields are named"), f.ty.clone());
        if matches!(kind, Kind::Plain | Kind::Binding) {
            labels.push(name.clone());
        }
        // How to show the value of `state`, for `cargo rustui snapshot --views`.
        let text = quote!(::rustui::inspect::Value);
        match kind {
            Kind::State(_) | Kind::Stored(..) => shown.push((name.clone(), quote!(state.with(|v| (&&#text(v)).text())))),
            Kind::Binding => shown.push((name.clone(), quote!((&&#text(&state.get())).text()))),
            Kind::StateObject(_) => shown.push((name.clone(), quote!((&&#text(&*state)).text()))),
            _ => {}
        }
        match kind {
            Kind::Plain if is_text(&ty) || is_number(&ty) => {
                params.push(quote!(#name: impl ::core::convert::Into<#ty>));
                conversions.push(quote!(let #name: #ty = #name.into();));
                values.push(quote!(#name));
                inputs.push(same(&name));
            }
            Kind::Plain => {
                params.push(quote!(#name: #ty));
                values.push(quote!(#name));
                inputs.push(same(&name));
            }
            Kind::Binding => {
                f.ty = syn::parse_quote!(::rustui::state::Binding<#ty>);
                params.push(quote!(#name: impl ::core::convert::Into<::rustui::state::Binding<#ty>>));
                conversions.push(quote!(let #name: ::rustui::state::Binding<#ty> = #name.into();));
                values.push(quote!(#name));
                inputs.push(same(&name));
            }
            Kind::State(initial) => {
                f.ty = syn::parse_quote!(::rustui::state::State<#ty>);
                let initial = match initial {
                    Some(e) if is_string(&ty) => quote!(::core::convert::Into::<#ty>::into(#e)),
                    Some(e) => quote!(#e),
                    None => quote!(::core::default::Default::default()),
                };
                let equality = equality(&ty);
                // Before the parameters move into the struct, so it can use them.
                states.push(quote!(let #name = ::rustui::state::State::<#ty>::comparing(#initial, #equality);));
                values.push(quote!(#name));
                binds.push(quote!(cx.state(&mut self.#name);));
            }
            Kind::Stored(place, key, default) => {
                f.ty = syn::parse_quote!(::rustui::state::AppStorage<#ty>);
                let default = match default {
                    Some(e) if is_string(&ty) => quote!(::core::convert::Into::<#ty>::into(#e)),
                    Some(e) => quote!(#e),
                    None => quote!(::core::default::Default::default()),
                };
                states.push(quote!(let #name = ::rustui::state::AppStorage::<#ty>::new(::rustui::storage::Place::#place, #key, #default);));
                values.push(quote!(#name));
            }
            Kind::StateObject(initial) => {
                f.ty = syn::parse_quote!(::rustui::state::StateObject<#ty>);
                let make = initial.map_or(quote!(::core::default::Default::default()), |e| quote!(#e));
                // Made once, when the view first appears, from its own copies
                // of the parameters it mentions.
                let used: Vec<_> = names.iter().filter(|n| mentions(&make, n)).collect();
                // Before the parameters move into the struct.
                objects.push(quote!(let #name = {
                    #(let #used = ::core::clone::Clone::clone(&#used);)*
                    ::rustui::state::StateObject::<#ty>::new(move || {
                        #(let #used = ::core::clone::Clone::clone(&#used);)*
                        #make
                    })
                };));
                values.push(quote!(#name));
                binds.push(quote!(cx.state_object(&mut self.#name);));
            }
            Kind::GestureState(initial, reset) => {
                f.ty = syn::parse_quote!(::rustui::gesture::GestureState<#ty>);
                let reset = reset.map(|r| quote!(.reset(#r)));
                states.push(quote!(let #name = ::rustui::gesture::GestureState::<#ty>::new(#initial)#reset;));
                values.push(quote!(#name));
                binds.push(quote!(cx.gesture_state(&mut self.#name);));
            }
            Kind::Scaled(base, style) => {
                f.ty = syn::parse_quote!(::rustui::state::ScaledMetric);
                values.push(quote!(#name: ::rustui::state::ScaledMetric::new(#base, #style)));
                binds.push(quote!(cx.scaled_metric(&mut self.#name);));
            }
            Kind::Namespace => {
                values.push(quote!(#name: ::core::default::Default::default()));
                binds.push(quote!(cx.namespace(&mut self.#name);));
            }
            Kind::Environment(key) => {
                f.ty = syn::parse_quote!(::rustui::state::Environment<#ty>);
                values.push(quote!(#name: ::core::default::Default::default()));
                binds.push(match key {
                    Some(key) => quote!(cx.environment_key(#key, &mut self.#name);),
                    None => quote!(cx.environment(&mut self.#name);),
                });
            }
        }
        fields.push(f);
    }
    let facts = shown.iter().map(|(name, value)| {
        let label = name.to_string();
        quote!({
            let state = ::core::clone::Clone::clone(&self.#name);
            cx.describe(#label, move || {
                #[allow(unused_imports)]
                use ::rustui::inspect::{Printable as _, Unprintable as _};
                #value
            });
        })
    });
    let facts = quote!(#[cfg(debug_assertions)] if cx.is_inspected() { #(#facts)* });
    let (attrs, vis, name, generics) = (&item.attrs, &item.vis, &item.ident, &item.generics);
    let (impl_generics, ty_generics, bounds) = generics.split_for_impl();
    // Views are values; the attribute may be there already.
    let is_clone = attrs.iter().any(|a| a.path().is_ident("derive") && a.meta.to_token_stream().to_string().contains("Clone"));
    let derive = (!is_clone).then(|| quote!(#[derive(::core::clone::Clone)]));
    let doc = format!("Creates a [`struct@{name}`].");
    let labels = check::labels(name, generics, &labels.iter().collect::<Vec<_>>());
    let mistakes = check::beside(None);
    Ok(quote! {
        #mistakes
        #labels
        #(#attrs)*
        #derive
        #vis struct #name #generics #bounds { #(#fields),* }

        #[doc = #doc]
        #[allow(non_snake_case, clippy::too_many_arguments)]
        #vis fn #name #impl_generics (#(#params),*) -> #name #ty_generics #bounds {
            #(#conversions)*
            #(#states)*
            #(#objects)*
            #name { #(#values),* }
        }

        impl #impl_generics ::rustui::view::Dynamic for #name #ty_generics #bounds {
            #[allow(unused_variables)]
            fn bind(&mut self, cx: &mut ::rustui::BindCx) { #(#binds)* #facts }
            #[allow(unused_variables, unused_imports, clippy::float_cmp, clippy::needless_borrow)]
            fn same(&self, other: &Self) -> bool {
                use ::rustui::view::{ComparableInput as _, HandleInput as _, OpaqueInput as _};
                true #(&& #inputs)*
            }
        }
    })
}

/// `==` for a type, if it has one.
pub fn equality(ty: &Type) -> TokenStream {
    quote!({
        #[allow(unused_imports)]
        use ::rustui::state::{HasEquality as _, HasNoEquality as _};
        (&&::rustui::state::Equality::<#ty>(::core::marker::PhantomData)).same()
    })
}

fn mentions(code: &TokenStream, name: &syn::Ident) -> bool {
    code.clone().into_iter().any(|t| match t {
        proc_macro2::TokenTree::Ident(i) => i == *name,
        proc_macro2::TokenTree::Group(g) => mentions(&g.stream(), name),
        _ => false,
    })
}

fn same(field: &syn::Ident) -> TokenStream {
    quote!((&&&::rustui::view::Input(&self.#field)).same(&other.#field))
}

pub fn is_string(ty: &Type) -> bool {
    matches!(ty, Type::Path(p) if p.qself.is_none() && p.path.is_ident("String"))
}

/// Types that literals convert to.
fn is_text(ty: &Type) -> bool {
    let is_resource = |p: &syn::TypePath| p.path.segments.last().is_some_and(|s| s.ident == "LocalizedStringResource");
    is_string(ty) || matches!(ty, Type::Path(p) if is_resource(p))
}

/// `Face(size: 52)` is as good as `52.0`.
pub fn is_number(ty: &Type) -> bool {
    matches!(ty, Type::Path(p) if p.qself.is_none() && p.path.is_ident("f64"))
}

/// `Vec2::ZERO, reset: Animation::BOUNCY`
fn gesture_state(input: syn::parse::ParseStream) -> Result<Kind> {
    let initial = input.parse()?;
    if input.is_empty() {
        return Ok(Kind::GestureState(initial, None));
    }
    input.parse::<syn::Token![,]>()?;
    let word: syn::Ident = input.parse()?;
    if word != "reset" {
        return Err(syn::Error::new(word.span(), "expected `reset: animation`"));
    }
    input.parse::<syn::Token![:]>()?;
    Ok(Kind::GestureState(initial, Some(input.parse()?)))
}

/// `16, relativeTo: .title`
fn scaled_metric(input: syn::parse::ParseStream) -> Result<Kind> {
    let base = input.parse()?;
    if input.is_empty() {
        return Ok(Kind::Scaled(base, quote!(::rustui::style::Font::BODY)));
    }
    input.parse::<syn::Token![,]>()?;
    let word: syn::Ident = input.parse()?;
    if word != "relativeTo" && word != "relative_to" {
        return Err(syn::Error::new(word.span(), "expected `relativeTo:` and a font, such as `.title`"));
    }
    input.parse::<syn::Token![:]>()?;
    Ok(Kind::Scaled(base, crate::builder::argument(input.parse()?, Some("Font"))?))
}

fn take_kind(f: &mut syn::Field) -> Result<Kind> {
    let mut kind = Kind::Plain;
    let mut error = None;
    f.attrs.retain(|a| {
        let found = if a.path().is_ident("state") || a.path().is_ident("state_object") {
            let initial = match &a.meta {
                syn::Meta::Path(_) => None,
                _ => match a.parse_args::<Expr>() {
                    Ok(e) => Some(Box::new(e)),
                    Err(e) => {
                        error = Some(e);
                        return false;
                    }
                },
            };
            if a.path().is_ident("state") { Kind::State(initial) } else { Kind::StateObject(initial) }
        } else if a.path().is_ident("app_storage") || a.path().is_ident("scene_storage") {
            let place = syn::Ident::new(if a.path().is_ident("app_storage") { "App" } else { "Scene" }, a.span());
            let args = a.parse_args_with(syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated);
            match args.map(|a| a.into_iter().map(Box::new).collect::<Vec<_>>()) {
                Ok(args) if (1..=2).contains(&args.len()) => {
                    let mut args = args.into_iter();
                    Kind::Stored(place, args.next().expect("there is one"), args.next())
                }
                Ok(_) => {
                    error = Some(syn::Error::new(a.span(), "this needs a key and perhaps a default, such as `#[app_storage(\"name\", \"Nobody\")]`"));
                    return false;
                }
                Err(e) => {
                    error = Some(e);
                    return false;
                }
            }
        } else if a.path().is_ident("binding") {
            Kind::Binding
        } else if a.path().is_ident("environment") {
            match &a.meta {
                syn::Meta::Path(_) => Kind::Environment(None),
                _ => match a.parse_args() {
                    Ok(key) => Kind::Environment(Some(key)),
                    Err(e) => {
                        error = Some(e);
                        return false;
                    }
                },
            }
        } else if a.path().is_ident("namespace") {
            Kind::Namespace
        } else if a.path().is_ident("scaled_metric") {
            match a.parse_args_with(scaled_metric) {
                Ok(kind) => kind,
                Err(e) => {
                    error = Some(e);
                    return false;
                }
            }
        } else if a.path().is_ident("gesture_state") {
            match a.parse_args_with(gesture_state) {
                Ok(kind) => kind,
                Err(e) => {
                    error = Some(e);
                    return false;
                }
            }
        } else if a.path().is_ident("focus_state") || a.path().is_ident("accessibility_focus_state") {
            // Its value says where the focus is; it cannot start anywhere.
            if !matches!(a.meta, syn::Meta::Path(_)) {
                error = Some(syn::Error::new(a.span(), "a focus state has no initial value"));
            }
            Kind::State(None)
        } else {
            return true;
        };
        if !matches!(kind, Kind::Plain) {
            error = Some(syn::Error::new(a.span(), "a field can only have one property wrapper"));
        }
        kind = found;
        false
    });
    error.map_or(Ok(kind), Err)
}

/// `impl UIViewRepresentable for Card` makes `Card` a view. Where there is no
/// UIKit, that says so.
fn represent(mut item: syn::ItemImpl) -> Result<TokenStream> {
    let name = item.trait_.as_ref().and_then(|t| t.0.segments.last()).map(|s| s.ident.to_string()).unwrap_or_default();
    let body = match name.as_str() {
        "UIViewRepresentable" => quote!(represent_view),
        "UIViewControllerRepresentable" => quote!(represent_controller),
        _ => {
            let at = item.trait_.as_ref().map_or(item.self_ty.span(), |t| t.0.span());
            return Err(syn::Error::new(at, "#[view] goes on a struct, or on an implementation of UIViewRepresentable or UIViewControllerRepresentable"));
        }
    };
    let has_coordinator = item.items.iter().any(|i| matches!(i, syn::ImplItem::Type(t) if t.ident == "Coordinator"));
    if !has_coordinator {
        item.items.push(syn::parse_quote!(
            type Coordinator = ();
        ));
        item.items.push(syn::parse_quote!(
            fn make_coordinator(&self) {}
        ));
    }
    let ty = &item.self_ty;
    let label = match &**ty {
        Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default(),
        _ => String::new(),
    };
    let (impl_generics, _, bounds) = item.generics.split_for_impl();
    Ok(quote! {
        #[cfg(target_os = "ios")]
        #item
        #[cfg(target_os = "ios")]
        impl #impl_generics ::rustui::view::View for #ty #bounds {
            fn body(self) -> impl ::rustui::view::View { ::rustui::ui_kit::#body(self) }
        }
        #[cfg(not(target_os = "ios"))]
        impl #impl_generics ::rustui::view::View for #ty #bounds {
            fn body(self) -> impl ::rustui::view::View { ::rustui::views::Unavailable(#label) }
        }
    })
}
