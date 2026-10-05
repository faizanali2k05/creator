use proc_macro::TokenStream;

#[proc_macro_attribute]
pub fn measured(_attribute: TokenStream, item: TokenStream) -> TokenStream {
    item
}

