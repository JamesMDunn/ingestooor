use proc_macro::TokenStream;
use quote::{quote, quote_spanned, ToTokens};
use syn::{parse_macro_input, spanned::Spanned, DeriveInput, LitStr};

//wrapper around Value for conversions
struct ValueWrapper(evalexpr::Value);

/// This macro is used to derive the Ingestooor SchemaTrait trait for a struct
/// The attribute `#[schema(name = "name", proc = "proc_name", topic)]` on the struct is used to specify the schema name and proc name.
/// ommision of the proc name will result in no database writing. The topic attribute will include the schema name as a topic
/// The attribute `#[topic]` on a field is used to specify that a field should be used as a topic.
/// ex:
/// ```rust,ignore
/// #[derive(Schema)]
/// #[schema(name = "my_schema", proc = "my_proc")]
/// struct MyStruct {
///   #[topic]
///   field1: String,
///   #[topic]
///   field2: i64,
///   field3: f64,
/// }
/// ```
/// This will cause the struct to write to the database through the proc `my_proc`.
/// The schema name will not be written to the database, nor will it be included as a topic value.
/// The topics will be `my_schema.field1.<value>` and `my_schema.field2.<value>`.
///
/// The supported types for topics are `String`, `i64`, `u64`, `f64`, and `bool`.
/// Optional fields are supported, and will be written as `null` if they are not present.
///
/// Topics are used by broadcastooor. You can subscribe to a topic and receive messages that
/// match the topic. Thus, the topic is used to filter messages.
#[proc_macro_derive(Schema, attributes(schema, topic))]
pub fn derive_schema(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    let name = &input.ident;

    //get the schema and proc name
    let mut schema_name: Option<LitStr> = None;
    let mut proc_name: Option<LitStr> = None;
    let mut include_schema_as_topic = false;
    for attr in input.attrs {
        if attr.path().is_ident("schema") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("name") {
                    let value = meta.value()?;
                    let s: LitStr = value.parse().expect("cannot parse name");
                    schema_name = Some(s);
                    Ok(())
                } else if meta.path.is_ident("proc") {
                    let value = meta.value()?;
                    let s: LitStr = value.parse().expect("cannot parse proc");
                    proc_name = Some(s);
                    Ok(())
                } else if meta.path.is_ident("topic") {
                    include_schema_as_topic = true;
                    Ok(())
                } else {
                    Err(meta.error("unrecognized schema"))
                }
            })
            .expect("cannot parse schema");
        }
    }
    let schema_name = schema_name.expect("schema name not found");
    let proc_name_expr = proc_name.map_or(quote! { None }, |proc_name| quote! { Some(#proc_name) });

    //get all the fields of the struct
    let fields = match input.data {
        syn::Data::Struct(ref data) => match data.fields {
            syn::Fields::Named(ref fields) => &fields.named,
            _ => unimplemented!(),
        },
        _ => unimplemented!(),
    };

    //get all the fields with the topic attribute and create a topic string
    let topics = fields.iter().filter_map(|field| {
        if field.attrs.iter().any(|attr| attr.path().is_ident("topic")) {
            let field_name = field.ident.as_ref().unwrap();
            let topic_prefix = format!("{}.{}.", schema_name.value(), field_name);
            //if its an option, unwrap or use null
            if field.ty.to_token_stream().into_iter().next().unwrap().to_string() == "Option" {
                let ret =
                    quote_spanned!(field.span()=>
                        #topic_prefix.to_string() + &self.#field_name.as_ref().unwrap_or(&"null".to_string())
                    );
                Some(
                    ret
                )
            } else {
                let ret =
                    quote_spanned!(field.span()=>
                        #topic_prefix.to_string() + &self.#field_name
                    );
                Some(
                    ret
                )
            }
        } else {
            None
        }
    //chain the schema name as a topic if the attribute is present
    }).chain(if include_schema_as_topic {
        Some(quote_spanned! {schema_name.span()=>
            #schema_name.to_string()
        })
    } else {
        None
    });

    //get all the fields that are supported types and add them to the context
    let get_expr_context_innards = fields.iter().filter_map(|field|{
        if let syn::Type::Path(tp) = &field.ty {
            let segments = &tp.path.segments;
            // Check len to avoid "type::SomeOtherType".
            if segments.len() == 1 {
                let field_name = field.ident.as_ref().unwrap();

                //create the value that will be set in the variable
                let mut val_assignment = if segments[0].ident == "String" {
                    quote_spanned! { field.span() =>
                        let val = evalexpr::Value::String(self.#field_name.clone());
                    }
                } else if segments[0].ident == "i64" {
                    quote_spanned! { field.span() =>
                        let val = evalexpr::Value::from(self.#field_name.clone());
                    }
                } else if segments[0].ident == "u64" {
                    quote_spanned! { field.span() =>
                        let val = if self.#field_name <= i64::MAX as u64 {
                            evalexpr::Value::Int(self.#field_name as i64)
                        } else {
                            evalexpr::Value::Int(i64::MAX)
                        };
                    }
                } else if segments[0].ident == "f64" {
                    quote_spanned! { field.span() =>
                        let val = evalexpr::Value::Float(self.#field_name);
                    }
                } else if segments[0].ident == "bool" {
                    quote_spanned! { field.span() =>
                        let val = evalexpr::Value::Boolean(self.#field_name);
                    }
                } else if segments[0].ident == "Option" {
                    let option_type = match segments[0].arguments {
                        syn::PathArguments::AngleBracketed(ref args) => {
                            if let syn::GenericArgument::Type(ref ty) = args.args.first().unwrap() {
                                ty.to_token_stream().into_iter().next().unwrap().to_string()
                            } else {
                                return None;
                            }
                        }
                        _ => return None,
                    };
                    if option_type == "String" {
                        quote_spanned! { field.span() =>
                            let val = if let Some(v) = &self.#field_name {
                                evalexpr::Value::String(v.clone())
                            } else {
                                evalexpr::Value::Empty
                            };
                        }
                    } else if option_type == "i64" {
                        quote_spanned! { field.span() =>
                            let val = if let Some(v) = self.#field_name {
                                evalexpr::Value::Int(v)
                            } else {
                                evalexpr::Value::Empty
                            };
                        }
                    } else if option_type == "u64" {
                        quote_spanned! { field.span() =>
                            let val = if let Some(v) = self.#field_name {
                                if v <= i64::MAX as u64 {
                                    evalexpr::Value::Int(v as i64)
                                } else {
                                    evalexpr::Value::Int(i64::MAX)
                                }
                            } else {
                                evalexpr::Value::Empty
                            };
                        }
                    } else if option_type == "f64" {
                        quote_spanned! { field.span() =>
                            let val = if let Some(v) = self.#field_name {
                                evalexpr::Value::Float(v)
                            } else {
                                evalexpr::Value::Empty
                            };
                        }
                    } else if option_type == "bool" {
                        quote_spanned! { field.span() =>
                            let val = if let Some(v) = self.#field_name {
                                evalexpr::Value::Boolean(v)
                            } else {
                                evalexpr::Value::Empty
                            };
                        }
                    } else {
                        return None;
                    }
                } else {
                    quote_spanned! { field.span() =>
                        let val = evalexpr::Value::from(self.#field_name.clone());
                    }
                };

                //create the code that adds the variable with the value
                val_assignment.extend(quote_spanned! { field.span() =>
                    evalexpr::ContextWithMutableVariables::set_value(
                        &mut context,
                        stringify!(#field_name).to_string(),
                        val
                    ).map_err(|e| {
                        log::error!("Failed to set value for {} cause: {}", stringify!(#field_name), e);
                        e
                    }).ok();
                });
                Some(val_assignment)
            } else {
                None
            }
        } else {
            None
        }
    });

    let expanded = quote! {
        impl super::SchemaTrait for #name {
            fn get_proc_name(&self) -> Option<&'static str> {
               #proc_name_expr
            }
            fn get_schema_name(&self) -> &'static str {
                #schema_name
            }
            fn get_topics(&self) -> Vec<String> {
                vec![
                    #(#topics),*
                ]
            }
            fn get_expr_context(&self) -> evalexpr::HashMapContext {
                let mut context = evalexpr::HashMapContext::new();

                //add a startsWith function
                evalexpr::ContextWithMutableFunctions::set_function(&mut context, "step::startsWith".to_string(), evalexpr::Function::new(|args| {
                    let args = evalexpr::Value::as_fixed_len_tuple(args, 2)?;
                    let arg1 = args[0].as_string()?.to_uppercase();
                    let arg2 = args[1].as_string()?.to_uppercase();
                    Ok(evalexpr::Value::Boolean(arg1.starts_with(&arg2)))
                })).unwrap();

                //add a endsWith function
                evalexpr::ContextWithMutableFunctions::set_function(&mut context, "step::endsWith".to_string(), evalexpr::Function::new(|args| {
                    let args = evalexpr::Value::as_fixed_len_tuple(args, 2)?;
                    let arg1 = args[0].as_string()?.to_uppercase();
                    let arg2 = args[1].as_string()?.to_uppercase();
                    Ok(evalexpr::Value::Boolean(arg1.ends_with(&arg2)))
                })).unwrap();

                //add a string_contains function
                evalexpr::ContextWithMutableFunctions::set_function(&mut context, "step::string_contains".to_string(), evalexpr::Function::new(|args| {
                    let args = evalexpr::Value::as_fixed_len_tuple(args, 2)?;
                    let arg1 = args[0].as_string()?.to_uppercase();
                    let arg2 = args[1].as_string()?.to_uppercase();
                    Ok(evalexpr::Value::Boolean(arg1.contains(&arg2)))
                })).unwrap();

                #(#get_expr_context_innards)
                *
                context
            }
        }
    };

    //eprintln!("expanded: {}", expanded);

    // Hand the output tokens back to the compiler
    TokenStream::from(expanded)
}
