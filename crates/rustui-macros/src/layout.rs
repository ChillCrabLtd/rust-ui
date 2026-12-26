use crate::check;
use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{Fields, Result, spanned::Spanned};

/// Makes a function named after a layout, which takes its fields and the views to
/// arrange.
pub fn expand(item: TokenStream) -> Result<TokenStream> {
    let mut item = check::a_struct("layout", &item)?;
    // A function cannot have the name of a unit struct.
    let named = match std::mem::replace(&mut item.fields, Fields::Unit) {
        Fields::Named(n) => n,
        Fields::Unit => syn::parse_quote!({}),
        f @ Fields::Unnamed(_) => return Err(syn::Error::new(f.span(), "#[layout] needs fields with names, as in `struct Flow { spacing: f64 }`")),
    };
    item.semi_token = None;
    item.fields = Fields::Named(named);
    let (mut params, mut names) = (Vec::new(), Vec::new());
    for f in &item.fields {
        let (name, ty) = (f.ident.clone().expect("fields are named"), &f.ty);
        // `Flow(spacing: 8)` is as good as `8.0`.
        params.push(if crate::view::is_number(ty) { quote!(#name: impl ::core::convert::Into<#ty>) } else { quote!(#name: #ty) });
        names.push(if crate::view::is_number(ty) { quote!(#name: #name.into()) } else { quote!(#name) });
    }
    let is_clone = item.attrs.iter().any(|a| a.path().is_ident("derive") && a.meta.to_token_stream().to_string().contains("Clone"));
    let derive = (!is_clone).then(|| quote!(#[derive(::core::clone::Clone)]));
    let (name, vis, all) = (&item.ident, &item.vis, format_ident!("{}Views", item.ident));
    let ty_generics = item.generics.split_for_impl().1;
    let mut generics = item.generics.clone();
    generics.params.push(syn::parse_quote!(__C: ::rustui::view::View));
    let (outer, inner, bounds) = generics.split_for_impl();
    let doc = format!("Arranges views with [`struct@{name}`].");
    let labels = check::labels(&all, &generics, &item.fields.iter().filter_map(|f| f.ident.as_ref()).collect::<Vec<_>>());
    Ok(quote! {
        #derive
        #item
        #[doc(hidden)]
        #[derive(::core::clone::Clone)]
        #vis struct #all #generics #bounds { layout: #name #ty_generics, content: __C }
        #labels
        #[doc = #doc]
        #[allow(non_snake_case, clippy::too_many_arguments)]
        #vis fn #name #outer (#(#params,)* content: __C) -> #all #inner #bounds {
            #all { layout: #name { #(#names),* }, content }
        }
        impl #outer ::rustui::view::Dynamic for #all #inner #bounds {}
        impl #outer ::rustui::view::View for #all #inner #bounds {
            fn body(self) -> impl ::rustui::view::View { ::rustui::views::Layout::content(self.layout, self.content) }
        }
    })
}
