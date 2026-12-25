use proc_macro2::TokenStream;
use quote::quote;
use syn::{Expr, Fields, ItemStruct, Result, Type, spanned::Spanned};

enum Kind {
    Plain,
    State(Option<Box<Expr>>),
    Binding,
    Environment,
}

pub fn expand(item: TokenStream) -> Result<TokenStream> {
    let mut item: ItemStruct = syn::parse2(item)?;
    let named = match std::mem::replace(&mut item.fields, Fields::Unit) {
        Fields::Named(n) => n.named,
        Fields::Unit => Default::default(),
        f @ Fields::Unnamed(_) => return Err(syn::Error::new(f.span(), "#[view] needs named fields")),
    };
    let mut fields = Vec::new();
    let mut params = Vec::new();
    let mut conversions = Vec::new();
    let mut values = Vec::new();
    let mut binds = Vec::new();
    for mut f in named {
        let kind = take_kind(&mut f)?;
        let (name, ty) = (f.ident.clone().expect("fields are named"), f.ty.clone());
        match kind {
            Kind::Plain if is_text(&ty) => {
                params.push(quote!(#name: impl ::core::convert::Into<#ty>));
                conversions.push(quote!(let #name: #ty = #name.into();));
                values.push(quote!(#name));
            }
            Kind::Plain => {
                params.push(quote!(#name: #ty));
                values.push(quote!(#name));
            }
            Kind::Binding => {
                f.ty = syn::parse_quote!(::rustui::state::Binding<#ty>);
                params.push(quote!(#name: impl ::core::convert::Into<::rustui::state::Binding<#ty>>));
                conversions.push(quote!(let #name: ::rustui::state::Binding<#ty> = #name.into();));
                values.push(quote!(#name));
            }
            Kind::State(initial) => {
                f.ty = syn::parse_quote!(::rustui::state::State<#ty>);
                let initial = match initial {
                    Some(e) if is_string(&ty) => quote!(::core::convert::Into::<#ty>::into(#e)),
                    Some(e) => quote!(#e),
                    None => quote!(::core::default::Default::default()),
                };
                values.push(quote!(#name: ::rustui::state::State::<#ty>::new(#initial)));
                binds.push(quote!(cx.state(&mut self.#name);));
            }
            Kind::Environment => {
                f.ty = syn::parse_quote!(::rustui::state::Environment<#ty>);
                values.push(quote!(#name: ::core::default::Default::default()));
                binds.push(quote!(cx.environment(&mut self.#name);));
            }
        }
        fields.push(f);
    }
    let (attrs, vis, name, generics) = (&item.attrs, &item.vis, &item.ident, &item.generics);
    let (impl_generics, ty_generics, bounds) = generics.split_for_impl();
    let doc = format!("Creates a [`struct@{name}`].");
    Ok(quote! {
        #(#attrs)*
        #vis struct #name #generics #bounds { #(#fields),* }

        #[doc = #doc]
        #[allow(non_snake_case, clippy::too_many_arguments)]
        #vis fn #name #impl_generics (#(#params),*) -> #name #ty_generics #bounds {
            #(#conversions)*
            #name { #(#values),* }
        }

        impl #impl_generics ::rustui::view::Dynamic for #name #ty_generics #bounds {
            #[allow(unused_variables)]
            fn bind(&mut self, cx: &mut ::rustui::BindCx) { #(#binds)* }
        }
    })
}

fn is_string(ty: &Type) -> bool {
    matches!(ty, Type::Path(p) if p.qself.is_none() && p.path.is_ident("String"))
}

/// Types that literals convert to.
fn is_text(ty: &Type) -> bool {
    let is_resource = |p: &syn::TypePath| p.path.segments.last().is_some_and(|s| s.ident == "LocalizedStringResource");
    is_string(ty) || matches!(ty, Type::Path(p) if is_resource(p))
}

fn take_kind(f: &mut syn::Field) -> Result<Kind> {
    let mut kind = Kind::Plain;
    let mut error = None;
    f.attrs.retain(|a| {
        let found = if a.path().is_ident("state") {
            match &a.meta {
                syn::Meta::Path(_) => Kind::State(None),
                _ => match a.parse_args::<Expr>() {
                    Ok(e) => Kind::State(Some(Box::new(e))),
                    Err(e) => {
                        error = Some(e);
                        return false;
                    }
                },
            }
        } else if a.path().is_ident("binding") {
            Kind::Binding
        } else if a.path().is_ident("environment") {
            Kind::Environment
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
