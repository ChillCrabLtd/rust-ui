use crate::check;
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::Result;

/// Makes a struct `Animatable` by all its fields but the ignored ones.
pub fn expand(item: TokenStream) -> Result<TokenStream> {
    let mut item = check::a_struct("animatable", &item)?;
    let mut fields = Vec::new();
    let is_view = item.attrs.iter().any(|a| a.path().is_ident("view"));
    for f in &mut item.fields {
        let before = f.attrs.len();
        f.attrs.retain(|a| !a.path().is_ident("animatable_ignored"));
        // State belongs to the view, and does not come from outside.
        let wrapped = ["state", "state_object", "binding", "environment", "focus_state", "gesture_state", "namespace"];
        let own = f.attrs.iter().any(|a| wrapped.iter().any(|w| a.path().is_ident(w)));
        if f.attrs.len() == before && !own {
            fields.extend(f.ident.clone());
        }
    }
    for a in &mut item.attrs {
        if a.path().is_ident("view") {
            *a = syn::parse_quote!(#[view(animatable)]);
        }
    }
    let is_clone = is_view || item.attrs.iter().any(|a| a.path().is_ident("derive") && a.meta.to_token_stream().to_string().contains("Clone"));
    let derive = (!is_clone).then(|| quote!(#[derive(::core::clone::Clone)]));
    let (name, (impl_generics, ty_generics, bounds)) = (&item.ident, item.generics.split_for_impl());
    // `Star(7, 0.4)`, as `#[view]` makes for views.
    let make = (!is_view && matches!(item.fields, syn::Fields::Named(_))).then(|| {
        let (vis, doc) = (&item.vis, format!("Creates a [`struct@{name}`]."));
        let (names, types): (Vec<_>, Vec<_>) = item.fields.iter().map(|f| (&f.ident, &f.ty)).unzip();
        let labels = check::labels(name, &item.generics, &names.iter().filter_map(|n| n.as_ref()).collect::<Vec<_>>());
        quote! {
            #labels
            #[doc = #doc]
            #[allow(non_snake_case, clippy::too_many_arguments, dead_code)]
            #vis fn #name #impl_generics (#(#names: #types),*) -> #name #ty_generics #bounds {
                #name { #(#names),* }
            }
        }
    });
    Ok(quote! {
        #derive
        #item
        #make
        impl #impl_generics ::rustui::views_api::Animatable for #name #ty_generics #bounds {
            fn animatable_data(&self) -> ::std::vec::Vec<f64> {
                #[allow(unused_mut)]
                let mut numbers = ::std::vec::Vec::new();
                #(::rustui::views_api::AnimatableValue::write(&self.#fields, &mut numbers);)*
                numbers
            }
            #[allow(unused_variables, unused_mut)]
            fn with_animatable_data(&self, mut data: &[f64]) -> Self {
                let mut new = ::core::clone::Clone::clone(self);
                #(new.#fields = ::rustui::views_api::AnimatableValue::read(&self.#fields, &mut data);)*
                new
            }
        }
    })
}
