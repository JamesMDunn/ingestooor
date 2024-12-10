use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, DeriveInput, LitStr};

#[proc_macro_derive(ClickhouseDooot, attributes(clickhouse))]
pub fn derive_ch_dooot(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;

    let mut table_name: Option<LitStr> = None;
    let mut queue_name: Option<LitStr> = None;

    for attr in &input.attrs {
        if attr.path().is_ident("clickhouse") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("table") {
                    let value = meta.value()?;
                    let s: LitStr = value.parse().expect("cannot parse table");
                    table_name = Some(s);
                    Ok(())
                } else if meta.path.is_ident("queue") {
                    let value = meta.value()?;
                    let s: LitStr = value.parse().expect("cannot parse queue");
                    queue_name = Some(s);
                    Ok(())
                } else {
                    Err(meta.error("unrecognized clickhouse"))
                }
            })
            .expect("cannot parse clickhouse");
        }
    }

    let expanded_table_name = match table_name {
        Some(s) => quote! {
            Some(#s)
        },
        None => quote! {
            None
        },
    };

    let expaneded_queue_name = match queue_name {
        Some(s) => quote! {
            Some(#s)
        },
        None => quote! {
            None
        },
    };

    let expanded = quote! {
        impl super::ClickhouseDoootTrait for #name {
            fn get_table_name(&self) -> Option<&'static str> {
                #expanded_table_name
            }
            fn get_queue_name(&self) -> Option<&'static str> {
                #expaneded_queue_name
            }
        }
    };

    TokenStream::from(expanded)
}
