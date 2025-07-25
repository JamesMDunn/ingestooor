use std::{
    collections::HashMap,
    env,
    fs::File,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

use anyhow::Result;
use clap::Parser;
use quote::quote;
use serde_json::Value;

#[derive(Parser, PartialEq, Eq, Debug)]
pub struct ParserGenArgs {
    #[clap(short)]
    pub idl: String,
    // Name of the program. Be sure to name this correctly.
    // This will be used to name the parser and the dooots.
    #[clap(short)]
    pub program_name: String,
    // Type of parser this is generating
    // (lending, staking, etc)
    #[clap(long)]
    pub parser_type: String,
    // if true, will not write to files
    #[clap(short, parse(try_from_str), default_value = "false")]
    pub dry_run: bool,
    /// Path to dooot directory (relative to workspace root)
    #[clap(
        long,
        default_value = "libs/step-common-rust/crates/ingestooor-sdk/src/dooot"
    )]
    pub dooot_dir: String,

    /// Path to parsers directory (relative to workspace root)
    #[clap(long, default_value = "crates/parsers/src/")]
    pub parsers_dir: String,
}

impl ParserGenArgs {
    pub fn get_dooot_path(&self) -> Result<PathBuf> {
        Ok(find_workspace_root()?.join(&self.dooot_dir))
    }

    pub fn get_parsers_path(&self) -> Result<PathBuf> {
        Ok(find_workspace_root()?.join(&self.parsers_dir))
    }
}

fn find_workspace_root() -> Result<PathBuf> {
    let mut current_dir = env::current_dir()?;

    loop {
        let cargo_toml = current_dir.join("Cargo.toml");
        if cargo_toml.exists() {
            if let Ok(content) = std::fs::read_to_string(&cargo_toml) {
                if content.contains("[workspace]") {
                    return Ok(current_dir);
                }
            }
        }

        if let Some(parent) = current_dir.parent() {
            current_dir = parent.to_path_buf();
        } else {
            return Err(anyhow::anyhow!("Could not find workspace root"));
        }
    }
}

fn main() -> Result<()> {
    let args = ParserGenArgs::parse();
    let mut file_path = env::current_dir()?;
    file_path.push(args.idl.clone());
    read_idl(file_path, args)?;

    Ok(())
}

fn read_idl(path: PathBuf, args: ParserGenArgs) -> Result<()> {
    // read file, see if it has anchor spec, else we need to convert it.

    let file = File::open(path.clone()).expect("to open idl");
    let idl: Value = serde_json::from_reader(file).expect("idl to be json");

    match idl.get("metadata") {
        Some(metadata) => match metadata.get("spec") {
            Some(_) => {
                println!("idl already converted");
                parse_idl(idl, args)?;
            }
            None => {
                // run commnad to anchor convert
                let mut anchor_convert = Command::new("anchor")
                    .args(["idl", "convert", path.to_str().unwrap()])
                    .stdout(Stdio::piped())
                    .spawn()?;
                let convert_data = anchor_convert
                    .stdout
                    .take()
                    .expect("anchor convert to have stdout");
                println!("reading stdout");

                let idl: Value = serde_json::from_reader(convert_data)?;
                parse_idl(idl, args)?;
            }
        },
        None => panic!("Add metadata.address to the idl"),
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdlKind {
    Struct,
    Enum,
}

#[derive(Debug)]
pub enum FieldType {
    U128,
    U64,
    U32,
    U16,
    U8,
    I128,
    I64,
    I32,
    I16,
    I8,
    F64,
    F32,
    String,
    Pubkey,
    Bool,

    // Strings will be names of the other types
    Struct(String),
    Enum(String),
    Array(Box<FieldType>, u64),
    Vec(Box<FieldType>),
    Option(Box<FieldType>),
}

impl FieldType {
    fn from_primitive_str(type_str: &str) -> Option<Self> {
        match type_str {
            "u128" => Some(FieldType::U128),
            "u64" => Some(FieldType::U64),
            "u32" => Some(FieldType::U32),
            "u16" => Some(FieldType::U16),
            "u8" => Some(FieldType::U8),
            "i128" => Some(FieldType::I128),
            "i64" => Some(FieldType::I64),
            "i32" => Some(FieldType::I32),
            "i16" => Some(FieldType::I16),
            "i8" => Some(FieldType::I8),
            "f64" => Some(FieldType::F64),
            "f32" => Some(FieldType::F32),
            "string" => Some(FieldType::String),
            "bool" => Some(FieldType::Bool),
            "pubkey" => Some(FieldType::Pubkey),
            _ => None,
        }
    }

    fn to_dooot_representation(&self) -> String {
        match self {
            FieldType::U128 => "String".to_string(),
            FieldType::U64 => "u64".to_string(),
            FieldType::U32 => "u32".to_string(),
            FieldType::U16 => "u16".to_string(),
            FieldType::U8 => "u8".to_string(),
            FieldType::I128 => "i128".to_string(),
            FieldType::I64 => "i64".to_string(),
            FieldType::I32 => "i32".to_string(),
            FieldType::I16 => "i16".to_string(),
            FieldType::I8 => "i8".to_string(),
            FieldType::F64 => "f64".to_string(),
            FieldType::F32 => "f32".to_string(),
            FieldType::String => "String".to_string(),
            FieldType::Bool => "bool".to_string(),
            FieldType::Pubkey => "String".to_string(),
            FieldType::Struct(name) => name.clone(),
            // enums to string for clickhouse
            FieldType::Enum(_) => "String".to_string(),
            FieldType::Array(inner, size) => {
                if let FieldType::U8 = **inner {
                    return "String".to_string();
                }
                format!("[{}; {}]", inner.to_dooot_representation(), size)
            }
            FieldType::Vec(inner) => format!("Vec<{}>", inner.to_dooot_representation()),
            FieldType::Option(inner) => format!("Option<{}>", inner.to_dooot_representation()),
        }
    }
    // Incoming tables for clickhouse
    fn to_incoming_table_representation(&self) -> String {
        match self {
            FieldType::U128 => "UInt128".to_string(),
            FieldType::U64 => "UInt64".to_string(),
            FieldType::U32 => "UInt32".to_string(),
            FieldType::U16 => "UInt16".to_string(),
            FieldType::U8 => "UInt8".to_string(),
            FieldType::I128 => "Int128".to_string(),
            FieldType::I64 => "Int64".to_string(),
            FieldType::I32 => "Int32".to_string(),
            FieldType::I16 => "Int16".to_string(),
            FieldType::I8 => "Int8".to_string(),
            FieldType::F64 => "Float64".to_string(),
            FieldType::F32 => "Float32".to_string(),
            FieldType::String => "String".to_string(),
            FieldType::Bool => "Bool".to_string(),
            FieldType::Pubkey => "String".to_string(),
            FieldType::Struct(name) => name.clone(),
            // enums to string for clickhouse
            FieldType::Enum(_) => "LowCardinality(String)".to_string(),
            FieldType::Array(inner, size) => {
                if let FieldType::U8 = **inner {
                    return format!("FixedString({})", size);
                }
                format!("[{}; {}]", inner.to_incoming_table_representation(), size)
            }
            FieldType::Vec(inner) => format!("Vec<{}>", inner.to_incoming_table_representation()),
            FieldType::Option(inner) => {
                format!("Option<{}>", inner.to_incoming_table_representation())
            }
        }
    }

    // Helper function to generate field reading code based on field type
    fn generate_field_read_code(&self) -> proc_macro2::TokenStream {
        match self {
            FieldType::Pubkey => quote! {
                reader.read_next_pubkey()?.to_string()
            },
            FieldType::String => quote! {
                reader.read_next_borsh_type::<String>()?
            },
            FieldType::U8 => quote! {
                reader.read_next_single_byte()?
            },
            FieldType::U16 => quote! {
                reader.read_next_le_u16()?
            },
            FieldType::U32 => quote! {
                reader.read_next_le_u32()?
            },
            FieldType::U64 => quote! {
                reader.read_next_le_u64()?
            },
            FieldType::U128 => quote! {
                reader.read_next_le_u128()?.to_string()
            },
            FieldType::I8 => quote! {
                reader.read_next_single_byte()? as i8
            },
            FieldType::I16 => quote! {
                reader.read_next_le_i16()?
            },
            FieldType::I32 => quote! {
                reader.read_next_le_i32()?
            },
            FieldType::I64 => quote! {
                reader.read_next_le_i64()?
            },
            FieldType::I128 => quote! {
                reader.read_next_le_i128()?
            },
            FieldType::Bool => quote! {
                reader.read_next_single_byte()? != 0
            },
            FieldType::F32 => quote! {
                reader.read_next_le_f32()?
            },
            FieldType::F64 => quote! {
                reader.read_next_le_f64()?
            },
            FieldType::Struct(struct_name) => {
                let struct_ident = syn::parse_str::<syn::Ident>(struct_name).unwrap();
                quote! {
                    reader.read_next_borsh_type::<#struct_ident>()?
                }
            }
            FieldType::Vec(_inner_type) => {
                quote! {
                    reader.read_next_borsh_type::<Vec<_>>()?
                }
            }
            FieldType::Array(_inner_type, size) => {
                quote! {
                    reader.read_next_borsh_type::<[_; #size]>()?
                }
            }
            FieldType::Option(_inner_type) => {
                quote! {
                    reader.read_next_borsh_type::<Option<_>>()?
                }
            }
            FieldType::Enum(_) => {
                quote! {
                    reader.read_next_borsh_type::<_>()?
                }
            }
        }
    }
}

fn parse_field_type_recursive(field_type: &Value) -> Result<FieldType> {
    // primitive types. ie "u64", "string", "bool", etc
    if field_type.is_string() {
        let type_str = field_type.as_str().unwrap();
        if let Some(primitive) = FieldType::from_primitive_str(type_str) {
            return Ok(primitive);
        } else {
            return Err(anyhow::anyhow!("Unknown primitive type: {}", type_str));
        }
    }

    if field_type.is_object() {
        // array types (including nested arrays)
        if let Some(array) = field_type.get("array") {
            let array = array.as_array().unwrap();
            let inner_type = parse_field_type_recursive(&array[0])?;
            let size = array[1].as_u64().unwrap();
            return Ok(FieldType::Array(Box::new(inner_type), size));
        }

        if let Some(vec_type) = field_type.get("vec") {
            let inner_type = parse_field_type_recursive(vec_type)?;
            return Ok(FieldType::Vec(Box::new(inner_type)));
        }

        if let Some(option_type) = field_type.get("option") {
            let inner_type = parse_field_type_recursive(option_type)?;
            return Ok(FieldType::Option(Box::new(inner_type)));
        }

        if let Some(defined) = field_type.get("defined") {
            let defined_name = defined.get("name").unwrap().as_str().unwrap().to_string();
            return Ok(FieldType::Struct(defined_name));
        }
    }

    Err(anyhow::anyhow!("Unknown field type: {:#?}", field_type))
}

fn create_type_def(name: String, field_type: &Value) -> Result<TypeDef> {
    let parsed_type = parse_field_type_recursive(field_type)?;
    Ok(TypeDef {
        name,
        field_type: parsed_type,
    })
}

pub struct AccountData {
    name: String,
    discrim: Vec<String>,
}

#[derive(Debug)]
pub struct TypeDef {
    name: String,
    field_type: FieldType,
}

#[derive(Debug)]
pub enum TypeKind {
    Struct(Vec<TypeDef>),
    Enum(EnumDef),
    // kind is 'type'
    Alias(FieldType),
}

#[derive(Debug)]
pub struct EnumDef {
    pub name: String,
    pub variants: Vec<String>,
}

fn parse_idl(idl: Value, args: ParserGenArgs) -> Result<()> {
    let program_name = args.program_name.clone();
    let accounts_arr = idl.get("accounts").expect("to find accounts in idl");
    let types_arr = idl.get("types").expect("to find types in idl");
    let program_id = idl
        .get("address")
        .expect("to find program id in idl")
        .as_str()
        .expect("to convert to string")
        .to_string();
    let mut account_data: HashMap<String, AccountData> = HashMap::new();
    let mut type_defs: HashMap<String, TypeKind> = HashMap::new();

    for acc in accounts_arr.as_array().expect("accounts to be array") {
        let name = acc
            .get("name")
            .expect("account to have name")
            .as_str()
            .expect("to convert to string");
        let discrim: Vec<String> = acc
            .get("discriminator")
            .expect("account to have discrim")
            .as_array()
            .expect("discrim to be an array")
            .clone()
            .iter_mut()
            .map(|x| x.as_u64().expect("discrims to be a number").to_string())
            .collect();

        account_data.insert(
            name.to_string(),
            AccountData {
                name: name.to_string(),
                discrim,
            },
        );
    }

    for t in types_arr.as_array().expect("types to be array") {
        let ty_type = t.get("type").expect("type to have a type");
        let parent_name = t
            .get("name")
            .expect("type to have a name")
            .as_str()
            .unwrap()
            .to_string();
        let kind = ty_type
            .get("kind")
            .expect("idl types type to have a kind")
            .as_str()
            .expect("kind to be a string");
        match kind {
            "enum" => {
                let variants = ty_type
                    .get("variants")
                    .expect("enum type to have variants")
                    .as_array()
                    .expect("variants to be an array");
                let mut ty_def = EnumDef {
                    name: parent_name.clone(),
                    variants: vec![],
                };
                for variant in variants {
                    let name = variant
                        .get("name")
                        .expect("enum variant to have name")
                        .as_str()
                        .unwrap()
                        .to_string();
                    ty_def.variants.push(name);
                }
                type_defs.insert(parent_name.to_string(), TypeKind::Enum(ty_def));
            }
            "struct" => {
                if !type_defs.contains_key(&parent_name) {
                    type_defs.insert(parent_name.clone(), TypeKind::Struct(vec![]));
                }
                let fields = ty_type.get("fields");
                let Some(fields) = fields else {
                    // this struct is empty entirely. We already initialized it above.
                    // I think this case happens for pdas that hold no data
                    continue;
                };

                let fields = fields.as_array().expect("fields struct to be array");

                for field in fields {
                    let child_name = field
                        .get("name")
                        .expect("field to have a name")
                        .as_str()
                        .unwrap()
                        .to_string();
                    let field_type = field.get("type").expect("field to have type");

                    let ty_def = create_type_def(child_name, field_type)?;

                    type_defs
                        .entry(parent_name.to_string())
                        .and_modify(|x| match x {
                            TypeKind::Struct(x) => x.push(ty_def),
                            _ => (),
                        });
                }
            }
            "type" => {
                let alias = ty_type.get("alias").unwrap();
                let alias_type = parse_field_type_recursive(alias)?;
                type_defs.insert(parent_name.to_string(), TypeKind::Alias(alias_type));
            }
            _ => panic!("unknown type kind {}", kind),
        }
    }

    let mut dooot_names = vec![];

    // Generate code for accounts dooots
    for account in account_data.iter() {
        let account_name = account.0;
        let account_type = type_defs.get(account_name).unwrap();
        let dooot_name = format!("{}{}", program_name, account_name);
        dooot_names.push(dooot_name.clone());
        let incoming_table = format!("incoming_ps_{}_{}_dooot", program_name, account_name);
        let queue_name = format!("ps_{}_{}_dooot", program_name, account_name);
        // for some reason need to parse the account name as an ident for formatter
        let account_name_ident = syn::parse_str::<syn::Ident>(account_name).unwrap();
        let fields = match account_type {
            TypeKind::Struct(fields) => fields,
            _ => panic!("Account type is not a struct"),
        };
        let field_definitions = fields
            .iter()
            .map(|field| {
                let field_name = syn::parse_str::<syn::Ident>(&field.name).unwrap();
                let rust_type_str = field.field_type.to_dooot_representation();
                let rust_type = syn::parse_str::<syn::Type>(&rust_type_str).unwrap();
                quote! {
                    pub #field_name: #rust_type,
                }
            })
            .collect::<Vec<_>>();
        let dooot = quote! {
            #[derive(
                Serialize, Deserialize, Debug, Clone, Default, Dooot, TS, ClickhouseDooot, clickhouse::Row,
            )]
            #[dooot(name = #dooot_name)]
            #[clickhouse(
                table = #incoming_table,
                queue = #queue_name,
                flush_ms = 5000
            )]
            pub struct #account_name_ident {
                 #[serde(
                    serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
                    deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
                )]
                pub time: NaiveDateTime,
                pub account_pubkey: String,
                #(#field_definitions)*
                pub closed: bool,
            }
        };

        let syntax_tree = syn::parse2(dooot).unwrap();
        let formatted_code = prettyplease::unparse(&syntax_tree);
        // todo write the dooots
    }

    // Generate code for all non-account types (enums, structs, type aliases)
    for (type_name, type_def) in type_defs.iter() {
        // Skip account types - they're handled separately above
        if account_data.contains_key(type_name) {
            continue;
        }

        let type_name_ident = syn::parse_str::<syn::Ident>(type_name).unwrap();

        match type_def {
            TypeKind::Enum(enum_def) => {
                let variant_definitions = enum_def
                    .variants
                    .iter()
                    .map(|variant_name| {
                        let variant_name_ident =
                            syn::parse_str::<syn::Ident>(variant_name).unwrap();
                        quote! { #variant_name_ident }
                    })
                    .collect::<Vec<_>>();

                let enum_def = quote! {
                    #[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
                    pub enum #type_name_ident {
                        #(#variant_definitions),*
                    }
                };

                let syntax_tree = syn::parse2(enum_def).unwrap();
                let formatted_code = prettyplease::unparse(&syntax_tree);
                println!("{}", formatted_code);
            }
            TypeKind::Struct(fields) => {
                let field_definitions = fields
                    .iter()
                    .map(|field| {
                        let field_name = syn::parse_str::<syn::Ident>(&field.name).unwrap();
                        let rust_type_str = field.field_type.to_dooot_representation();
                        let rust_type = syn::parse_str::<syn::Type>(&rust_type_str).unwrap();
                        quote! {
                            pub #field_name: #rust_type,
                        }
                    })
                    .collect::<Vec<_>>();

                let struct_def = quote! {
                    #[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
                    pub struct #type_name_ident {
                        #(#field_definitions)*
                    }
                };

                let syntax_tree = syn::parse2(struct_def).unwrap();
                let formatted_code = prettyplease::unparse(&syntax_tree);
                println!("{}", formatted_code);
            }
            TypeKind::Alias(alias_type) => {
                let rust_type_str = alias_type.to_dooot_representation();
                let rust_type = syn::parse_str::<syn::Type>(&rust_type_str).unwrap();

                let alias_def = quote! {
                    pub type #type_name_ident = #rust_type;
                };

                let syntax_tree = syn::parse2(alias_def).unwrap();
                let formatted_code = prettyplease::unparse(&syntax_tree);
                println!("{}", formatted_code);
            }
        }
    }

    // generate parser file
    let discriminator_constants = account_data
        .iter()
        .map(|(account_name, account_data)| {
            let const_name = format!("{}_DISCRIMINATOR", account_name.to_uppercase());
            let const_name_ident = syn::parse_str::<syn::Ident>(&const_name).unwrap();
            let discriminator_bytes = account_data
                .discrim
                .iter()
                .map(|d| d.parse::<u8>().unwrap())
                .collect::<Vec<_>>();

            quote! {
                const #const_name_ident: &[u8] = &[#(#discriminator_bytes),*];
            }
        })
        .collect::<Vec<_>>();

    let dooot_imports = dooot_names
        .iter()
        .map(|name| {
            let dooot_name = format!("Ps{}Dooot", name);
            syn::parse_str::<syn::Ident>(&dooot_name).unwrap()
        })
        .collect::<Vec<_>>();

    let account_imports = account_data
        .keys()
        .map(|name| syn::parse_str::<syn::Ident>(name).unwrap())
        .collect::<Vec<_>>();
    let program_id_const = format!("{}_PROGRAM_ID", program_name.to_uppercase());
    let program_id_const_ident = syn::parse_str::<syn::Ident>(&program_id_const).unwrap();
    let program_id_literal = format!("\"{}\"", program_id);
    let program_id_indent = syn::parse_str::<syn::LitStr>(&program_id_literal).unwrap();

    let program_name_ident = syn::parse_str::<syn::Ident>(&program_name).unwrap();
    let program_name_gen = format!("{}_gen", program_name.to_lowercase());
    let program_name_gen_ident = syn::parse_str::<syn::Ident>(&program_name_gen).unwrap();

    let match_arms = account_data
        .iter()
        .map(|(account_name, _account_data)| {
            let const_name = format!("{}_DISCRIMINATOR", account_name.to_uppercase());
            let const_name_ident = syn::parse_str::<syn::Ident>(&const_name).unwrap();
            // todo we probably need to generate the account type struct
            let account_type_ident = syn::parse_str::<syn::Ident>(account_name).unwrap();
            let dooot_variant = format!("Ps{}{}", program_name, account_name);
            let dooot_variant_ident = syn::parse_str::<syn::Ident>(&dooot_variant).unwrap();
            let dooot_struct = format!("Ps{}{}Dooot", program_name, account_name);
            let dooot_struct_ident = syn::parse_str::<syn::Ident>(&dooot_struct).unwrap();

            let account_type = type_defs.get(account_name).unwrap();
            let fields = match account_type {
                TypeKind::Struct(fields) => fields,
                _ => panic!("Account type is not a struct"),
            };

            // Generate inline field assignments for dooot building
            let field_assignments = fields
                .iter()
                .map(|field| {
                    let field_name = syn::parse_str::<syn::Ident>(&field.name).unwrap();
                    let field_read = field.field_type.generate_field_read_code();
                    quote! { #field_name: #field_read }
                })
                .collect::<Vec<_>>();

            quote! {
                #const_name_ident => {
                    let mut reader = StepAccountReader::new(&data[8..]);

                    let dooot = Dooot::#dooot_variant_ident(#dooot_struct_ident {
                        time,
                        account_pubkey: acct.pubkey.to_string(),
                        #(#field_assignments,)*
                        closed,
                    });
                    dooots.push(dooot);
                }
            }
        })
        .collect::<Vec<_>>();

    let parser_def = quote! {
        use std::str::FromStr;
        use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};
        use anyhow::Result;
        use async_trait::async_trait;
        use borsh::BorshDeserialize;
        use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
        use step_ingestooor_idl_gens::#program_name_gen_ident::#program_name_ident::accounts::{
            #(#account_imports),*
        };
        use step_ingestooor_sdk::{
            dooot::{
                Dooot, #(#dooot_imports),*
            },
            trait_defs::{cache::TimeSeriesCacheLike, transaction::TransactionLike},
            utils::{step_account_reader::StepAccountReader, step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
        };

        pub const #program_id_const_ident: &str = #program_id_indent;

        #(#discriminator_constants)*

        pub struct #program_name_ident;

        #[async_trait]
        impl TransactionParserTrait for #program_name_ident {
            fn get_name(&self) -> &'static str {
                stringify!(#program_name_ident)
            }

            fn get_filters(&self) -> Vec<TransactionParserFilter> {
                vec![TransactionParserFilter::ProgramId(
                    #program_id_const_ident.to_string()
                )]
            }

            async fn invoke(
                &self,
                txn: &impl TransactionLike,
                dooots: &mut Vec<Dooot>,
                _ts_cache: &impl TimeSeriesCacheLike,
                _step_utils: &StepUtils,
            ) -> Result<()> {
                let time = txn.get_block_time();
                let acct_iter = txn.iter_accounts().filter(|a| {
                    (a.pre_owner_program == Some(#program_id_const_ident)
                        || a.post_owner_program == Some(#program_id_const_ident))
                        && a.datum_changed
                });

                for acct in acct_iter {
                    let pre_data = acct.unpack_pre_datum()?.map(|d| (d.is_empty(), d));
                    let post_data = acct.unpack_post_datum()?.map(|d| (d.is_empty(), d));

                    let (closed, data) = match (pre_data, post_data) {
                        (_, Some((false, post))) => (false, post),
                        (Some((false, pre)), None | Some((true, _))) => (true, pre),
                        _ => continue,
                    };

                    let Some(disc) = data.get(..8) else {
                        continue;
                    };

                    match disc {
                        #(#match_arms)*
                        _ => continue,
                    }
                }

                Ok(())
            }
        }

        impl StateSource for #program_name_ident {
            fn get_name(&self) -> &'static str {
                #program_name_ident
            }

            async fn get_state(
                &self,
                _config: Option<String>,
                acct_provider: impl crate::state_source::AccountProvider,
                tx: std::sync::mpsc::SyncSender<Dooot>,
                _ts_cache: &impl TimeSeriesCacheLike,
            ) -> Result<()> {
                // TODO: Implement state source logic
                Ok(())
            }
        }
    };

    let syntax_tree = syn::parse2(parser_def).unwrap();
    let formatted_code = prettyplease::unparse(&syntax_tree);

    if args.dry_run {
        println!("Would have written parser: {}", formatted_code);
        return Ok(());
    }

    let parsers_path = args.get_parsers_path()?;
    let parser_type_dir = parsers_path.join(&args.parser_type);

    if parser_type_dir.exists() {
        let parser_file_path = parser_type_dir.join(format!("{}.rs", program_name.to_lowercase()));
        let mut parser_file = File::create(&parser_file_path)?;
        parser_file.write_all(formatted_code.as_bytes())?;

        let mod_rs_path = parser_type_dir.join("mod.rs");
        if mod_rs_path.exists() {
            let mut mod_content = std::fs::read_to_string(&mod_rs_path)?;
            let module_line = format!("pub mod {};\n", program_name.to_lowercase());

            if !mod_content.contains(&format!("pub mod {};", program_name.to_lowercase())) {
                mod_content.push_str(&module_line);
                std::fs::write(&mod_rs_path, mod_content)?;
            }
        } else {
            let module_line = format!("pub mod {};\n", program_name.to_lowercase());
            std::fs::write(&mod_rs_path, module_line)?;
        }

        println!(
            "Added parser to existing directory: {}",
            parser_type_dir.display()
        );
    } else {
        std::fs::create_dir_all(&parser_type_dir)?;

        let parser_file_path = parser_type_dir.join(format!("{}.rs", program_name.to_lowercase()));
        let mut parser_file = File::create(&parser_file_path)?;
        parser_file.write_all(formatted_code.as_bytes())?;
        let mod_rs_path = parser_type_dir.join("mod.rs");
        let module_line = format!("pub mod {};\n", program_name.to_lowercase());
        std::fs::write(&mod_rs_path, module_line)?;

        let lib_rs_path = parsers_path.join("lib.rs");
        let lib_content = std::fs::read_to_string(&lib_rs_path)?;
        let new_module_line = format!("pub mod {};\n", args.parser_type);

        let lines: Vec<&str> = lib_content.lines().collect();
        let mut insert_index = 0;

        for (i, line) in lines.iter().enumerate() {
            if line.starts_with("pub mod ") {
                insert_index = i + 1;
            } else if !line.trim().is_empty() && !line.starts_with("pub mod ") {
                break;
            }
        }

        if !lib_content.contains(&format!("pub mod {};", args.parser_type)) {
            let mut new_lines = lines;
            new_lines.insert(insert_index, &new_module_line);
            let new_content = new_lines.join("\n");
            std::fs::write(&lib_rs_path, new_content)?;
        }

        println!(
            "Created new parser directory: {}",
            parser_type_dir.display()
        );
    }

    println!(
        "Parser generated successfully for {} in {}",
        program_name, args.parser_type
    );
    Ok(())
}
