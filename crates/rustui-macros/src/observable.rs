use crate::check;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Error, Fields, Path, Result, Token, punctuated::Punctuated, spanned::Spanned};

pub fn expand(item: TokenStream) -> Result<TokenStream> {
    let mut item = check::a_struct("observable", &item)?;
    if !item.generics.params.is_empty() {
        return Err(Error::new(item.generics.span(), "#[observable] does not support generics"));
    }
    let named = match std::mem::replace(&mut item.fields, Fields::Unit) {
        Fields::Named(n) => n.named,
        f => return Err(Error::new(f.span(), "#[observable] needs fields with names, as in `struct Cart { items: Vec<Item> }`")),
    };
    let (mut defaults, mut debugs) = (false, false);
    let mut attrs = Vec::new();
    for a in std::mem::take(&mut item.attrs) {
        if !a.path().is_ident("derive") {
            attrs.push(a);
            continue;
        }
        for path in a.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)? {
            match path.segments.last().map(|s| s.ident.to_string()).as_deref() {
                Some("Default") => defaults = true,
                Some("Debug") => debugs = true,
                // Models are shared, so these mean the same for all of them.
                Some("Clone" | "PartialEq" | "Eq") => {}
                _ => return Err(Error::new(path.span(), "an observable model is shared, and can only derive `Default` and `Debug`")),
            }
        }
    }
    let (vis, name) = (&item.vis, &item.ident);
    let storage = format_ident!("{name}Fields");
    let (mut fields, mut params, mut values, mut names) = (vec![], vec![], vec![], vec![]);
    for mut f in named {
        let count = f.attrs.len();
        f.attrs.retain(|a| !a.path().is_ident("observation_ignored"));
        let (field, ty) = (f.ident.clone().expect("fields are named"), f.ty.clone());
        let is_string = super::view::is_string(&ty);
        params.push(if is_string { quote!(#field: impl ::core::convert::Into<#ty>) } else { quote!(#field: #ty) });
        let value = if is_string { quote!(#field.into()) } else { quote!(#field) };
        if f.attrs.len() == count {
            f.ty = syn::parse_quote!(::rustui::state::Observed<#ty>);
            let equality = super::view::equality(&ty);
            values.push(quote!(#field: ::rustui::state::Observed::comparing(#value, #equality)));
        } else {
            values.push(if is_string { quote!(#field: #value) } else { value });
        }
        fields.push(f);
        names.push(field);
    }
    let labels = check::labels(name, &item.generics, &names.iter().collect::<Vec<_>>());
    let default = defaults.then(|| {
        let empty = names.iter().map(|_| quote!(::core::default::Default::default()));
        // Text parameters are generic, which `default()` cannot decide.
        let empty = empty.zip(&fields).map(|(e, f)| if is_text(f) { quote!(::std::string::String::new()) } else { e });
        quote!(impl ::core::default::Default for #name { fn default() -> Self { #name(#(#empty),*) } })
    });
    let debug = debugs.then(|| {
        let labels = names.iter().map(|n| n.to_string());
        let title = name.to_string();
        quote!(impl ::core::fmt::Debug for #name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(#title)#(.field(#labels, &self.#names))*.finish()
            }
        })
    });
    let (doc, storage_doc) = (format!("Creates a [`struct@{name}`]."), format!("The fields of a [`struct@{name}`]."));
    Ok(quote! {
        #labels
        #(#attrs)*
        #vis struct #name { fields: ::std::rc::Rc<#storage> }

        #[doc = #storage_doc]
        #vis struct #storage { #(#fields),* }

        #[doc = #doc]
        #[allow(non_snake_case, clippy::too_many_arguments)]
        #vis fn #name(#(#params),*) -> #name {
            #name { fields: ::std::rc::Rc::new(#storage { #(#values),* }) }
        }
        impl #name {
            #[doc(hidden)]
            pub fn __field<T: ::core::clone::Clone + 'static>(
                &self,
                get: fn(&#storage) -> &::rustui::state::Observed<T>,
                _: fn(&mut #storage) -> &mut ::rustui::state::Observed<T>,
            ) -> ::rustui::state::Binding<T> {
                get(&self.fields).binding()
            }
        }
        impl ::core::ops::Deref for #name {
            type Target = #storage;
            fn deref(&self) -> &#storage { &self.fields }
        }
        /// Copies share the same values.
        impl ::core::clone::Clone for #name {
            fn clone(&self) -> Self { #name { fields: ::std::rc::Rc::clone(&self.fields) } }
        }
        /// Equal only to itself and its copies.
        impl ::core::cmp::PartialEq for #name {
            fn eq(&self, other: &Self) -> bool { ::std::rc::Rc::ptr_eq(&self.fields, &other.fields) }
        }
        #default
        #debug
    })
}

/// Whether a field holds a `String`, observed or not.
fn is_text(f: &syn::Field) -> bool {
    use quote::ToTokens;
    let ty = f.ty.to_token_stream().to_string().replace(' ', "");
    ty == "String" || ty == "::rustui::state::Observed<String>"
}
