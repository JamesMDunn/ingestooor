use std::{
    collections::HashMap,
    env,
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::Result;
use clap::{Args, Parser};

use quote::quote;
use serde_json::Value;

#[derive(Parser, PartialEq, Eq, Debug)]
pub struct ParserGenArgs {
    #[clap(short)]
    pub idl: String,
    #[clap(short)]
    pub program_name: String,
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

    fn to_string_representation(&self) -> String {
        match self {
            FieldType::U128 => "u128".to_string(),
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
            FieldType::Pubkey => "Pubkey".to_string(),
            FieldType::Struct(name) => name.clone(),
            FieldType::Enum(name) => name.clone(),
            FieldType::Array(inner, size) => {
                format!("[{}; {}]", inner.to_string_representation(), size)
            }
            FieldType::Vec(inner) => format!("Vec<{}>", inner.to_string_representation()),
            FieldType::Option(inner) => format!("Option<{}>", inner.to_string_representation()),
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

        // vec types
        if let Some(vec_type) = field_type.get("vec") {
            let inner_type = parse_field_type_recursive(vec_type)?;
            return Ok(FieldType::Vec(Box::new(inner_type)));
        }

        // option types
        if let Some(option_type) = field_type.get("option") {
            let inner_type = parse_field_type_recursive(option_type)?;
            return Ok(FieldType::Option(Box::new(inner_type)));
        }

        // defined types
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
    let program_name = args.program_name;
    let accounts_arr = idl.get("accounts").expect("to find accounts in idl");
    let types_arr = idl.get("types").expect("to find types in idl");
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

    for account in account_data.iter() {
        let account_name = account.0;
        let account_type = type_defs.get(account_name).unwrap();
        let dooot_name = format!("{}{}", program_name, account_name);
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
                let rust_type_str = field.field_type.to_string_representation();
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
        println!("{}", formatted_code);
    }

    Ok(())
}
