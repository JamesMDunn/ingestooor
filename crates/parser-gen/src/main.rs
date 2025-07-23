use std::{
    collections::HashMap,
    env,
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::Result;
use clap::{Args, Parser};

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
    // get new idl
    let file = File::open(path.clone()).expect("to open idl");
    let idl: Value = serde_json::from_reader(file).expect("idl to be json");

    match idl.get("metadata") {
        Some(metadata) => match metadata.get("spec") {
            Some(_) => {
                println!("idl already converted");
                parse_idl(idl, args);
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

    // strings will be names of the other types
    Struct(String),
    Option(String),
    Enum(String),
    Array(String, u64),
    Vec(String),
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
                    // aka property name
                    let child_name = field
                        .get("name")
                        .expect("field to have a name")
                        .as_str()
                        .unwrap()
                        .to_string();
                    let field_type = field.get("type").expect("field to have type");

                    if field_type.is_object() {
                        let field = field_type;
                        let maybe_array = field.get("array");
                        if let Some(array) = maybe_array {
                            let array = array.as_array().unwrap();
                            let array_type = array[0].clone();
                            let array_size = array[1].as_u64();
                            if array_type.is_object() {
                                let nested_array = array_type.get("array");
                                if nested_array.is_some() {
                                    //TODO handle this better
                                    let nested_array = nested_array.unwrap();
                                } else {
                                    // it will be some defined type.
                                    println!("{}", field);
                                    handle_defined_type(
                                        &parent_name,
                                        &child_name,
                                        &array_type,
                                        &mut type_defs,
                                        array_size,
                                    );
                                }
                            } else if array_type.is_string() {
                                let ty_def = TypeDef {
                                    name: child_name.to_string(),
                                    field_type: FieldType::Array(
                                        array_type.as_str().unwrap().to_string(),
                                        array_size.unwrap(),
                                    ),
                                };
                                type_defs
                                    .entry(parent_name.to_string())
                                    .and_modify(|x| match x {
                                        TypeKind::Struct(x) => x.push(ty_def),
                                        _ => (),
                                    });
                            } else {
                                panic!("Unknown key in array type");
                            };
                        } else if field.get("defined").is_some() {
                            // maybe we could continue and get assigned later.
                            handle_defined_type(
                                &parent_name,
                                &child_name,
                                &field,
                                &mut type_defs,
                                None,
                            );
                        } else if field.get("vec").is_some() {
                            // similar to handle def type copied for now
                            let child_type = field.get("vec").unwrap();
                            if let Some(defined) = child_type.get("defined") {
                                let defined_name =
                                    defined.get("name").unwrap().as_str().unwrap().to_string();
                                let ty_def = TypeDef {
                                    name: child_name.to_string(),
                                    field_type: FieldType::Vec(defined_name.to_string()),
                                };

                                type_defs
                                    .entry(parent_name.to_string())
                                    .and_modify(|x| match x {
                                        TypeKind::Struct(x) => x.push(ty_def),
                                        _ => (),
                                    });
                            } else if child_type.is_string() {
                                let child_type = child_type.as_str().unwrap().to_string();
                                let ty_def = TypeDef {
                                    name: child_name.to_string(),
                                    field_type: FieldType::Vec(child_type.to_string()),
                                };

                                type_defs
                                    .entry(parent_name.to_string())
                                    .and_modify(|x| match x {
                                        TypeKind::Struct(x) => x.push(ty_def),
                                        _ => (),
                                    });
                            } else {
                                panic!("Unknown vec type {:#?}", field);
                            };
                        } else if field.get("option").is_some() {
                            // could be stringed data type option: "f64" or defined type
                            let child_type = field.get("option").unwrap();
                            if child_type.is_string() {
                                let child_type = child_type.as_str().unwrap().to_string();
                                let ty_def = TypeDef {
                                    name: child_name.to_string(),
                                    field_type: FieldType::Option(child_type),
                                };
                                type_defs
                                    .entry(parent_name.to_string())
                                    .and_modify(|x| match x {
                                        TypeKind::Struct(x) => x.push(ty_def),
                                        _ => (),
                                    });
                            } else if child_type.is_object() {
                                let defined = child_type.get("defined").unwrap();
                                let defined_name =
                                    defined.get("name").unwrap().as_str().unwrap().to_string();
                                let ty_def = TypeDef {
                                    name: child_name.to_string(),
                                    field_type: FieldType::Option(defined_name.to_string()),
                                };
                                type_defs
                                    .entry(parent_name.to_string())
                                    .and_modify(|x| match x {
                                        TypeKind::Struct(x) => x.push(ty_def),
                                        _ => (),
                                    });
                            } else {
                                panic!("Unknown option type {:#?}", field);
                            }
                        } else {
                            // todo handle options here which can be a defined type, handle that above
                            panic!("Unknown nested type {:#?}", field);
                        }
                    }
                    if field_type.is_string() {
                        let field_type_str = field_type.as_str().unwrap();
                        let field_type = match field_type_str {
                            "u128" => FieldType::U128,
                            "u64" => FieldType::U64,
                            "u32" => FieldType::U32,
                            "u16" => FieldType::U16,
                            "u8" => FieldType::U8,
                            "i128" => FieldType::I128,
                            "i64" => FieldType::I64,
                            "i32" => FieldType::I32,
                            "i16" => FieldType::I16,
                            "i8" => FieldType::I8,
                            "f64" => FieldType::F64,
                            "f32" => FieldType::F32,
                            "string" => FieldType::String,
                            "bool" => FieldType::Bool,
                            "pubkey" => FieldType::Pubkey,
                            _ => panic!("unknown field type {}", field_type_str),
                        };
                        let ty_def = TypeDef {
                            name: child_name.to_string(),
                            field_type,
                        };

                        type_defs
                            .entry(parent_name.to_string())
                            .and_modify(|x| match x {
                                TypeKind::Struct(x) => x.push(ty_def),
                                _ => (),
                            });
                    }
                }
            }
            "type" => {
                let alias = ty_type.get("alias").unwrap();
                //todo same logic as structs
                let alias_type = alias.get("array");
                if alias_type.is_some() {
                    let alias = alias_type.unwrap().as_array().unwrap();
                    // todo only handling array for now
                    let ty = alias[0].as_str().unwrap().to_string();
                    let size = alias[1].as_u64().unwrap();

                    type_defs.insert(
                        parent_name.to_string(),
                        TypeKind::Alias(FieldType::Array(ty, size)),
                    );
                } else {
                    panic!("Unknown alias type {}", alias);
                }
            }
            _ => panic!("unknown type kind {}", kind),
        }
    }
    println!("{:#?}", type_defs);

    Ok(())
}

fn handle_defined_type(
    parent_name: &String,
    child_name: &String,
    child_type: &Value,
    type_defs: &mut HashMap<String, TypeKind>,
    array_size: Option<u64>,
) {
    let ty_def = if let Some(defined) = child_type.get("defined") {
        if let Some(array_size) = array_size {
            TypeDef {
                name: child_name.to_string(),
                field_type: FieldType::Array(child_name.to_string(), array_size),
            }
        } else {
            let defined_name = defined.get("name").unwrap().as_str().unwrap().to_string();
            TypeDef {
                name: child_name.to_string(),
                field_type: FieldType::Struct(defined_name),
            }
        }
    } else {
        panic!("Unknown defined type {:#?}", child_type);
    };

    type_defs
        .entry(parent_name.to_string())
        .and_modify(|x| match x {
            TypeKind::Struct(x) => x.push(ty_def),
            _ => (),
        });
}
