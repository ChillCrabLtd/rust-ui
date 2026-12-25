use crate::check;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{Error, ItemFn, LitStr, Result};

/// Registers a function that returns a view, in debug builds.
pub fn expand(attribute: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let f: ItemFn = syn::parse2(item).map_err(|_| Error::new(Span::call_site(), "#[preview] goes on a function that returns a view"))?;
    if let Some(p) = f.sig.inputs.first() {
        return Err(Error::new_spanned(p, "a preview has no parameters; call the view with examples in it"));
    }
    let name = &f.sig.ident;
    let title = if attribute.is_empty() {
        // `empty_list` as "Empty list".
        let words = name.to_string().trim_start_matches("r#").replace('_', " ");
        words[..1].to_uppercase() + &words[1..]
    } else {
        syn::parse2::<LitStr>(attribute).map_err(|e| Error::new(e.span(), "expected a title, as in #[preview(\"Empty list\")]"))?.value()
    };
    let mistakes = check::beside(None);
    Ok(quote! {
        #mistakes
        #[cfg(debug_assertions)]
        #f
        #[cfg(debug_assertions)]
        ::rustui::resource::inventory::submit! {
            ::rustui::preview::Preview::new(#title, ::core::file!(), ::core::line!(), || ::rustui::view::AnyView::new(#name()))
        }
    })
}
