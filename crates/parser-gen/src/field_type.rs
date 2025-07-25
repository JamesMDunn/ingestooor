use anyhow::Result;
use quote::quote;
use serde_json::Value;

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

#[derive(Debug)]
pub struct TypeDef {
    pub name: String,
    pub field_type: FieldType,
}

impl TypeDef {
    pub fn create_type_def(name: String, field_type: &Value) -> Result<Self> {
        let parsed_type = parse_field_type_recursive(field_type)?;
        Ok(Self {
            name,
            field_type: parsed_type,
        })
    }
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

impl FieldType {
    pub fn from_primitive_str(type_str: &str) -> Option<Self> {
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

    pub fn to_dooot_representation(&self) -> String {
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
            //TODO we need to handle vec type sizes. The size of the vec is unknown when we find it here.
            // Its known in the definition of the type, but not here.
            FieldType::Vec(inner) => format!("Vec<{}>", inner.to_dooot_representation()),
            FieldType::Option(inner) => format!("Option<{}>", inner.to_dooot_representation()),
        }
    }
    // Incoming tables for clickhouse
    pub fn to_incoming_table_representation(&self) -> String {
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
    pub fn generate_field_read_code(&self) -> proc_macro2::TokenStream {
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

pub fn parse_field_type_recursive(field_type: &Value) -> Result<FieldType> {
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
