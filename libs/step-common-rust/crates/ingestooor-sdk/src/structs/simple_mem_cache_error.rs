use thiserror::Error;

#[derive(Error, Debug)]
pub enum SimpleMemCacheError {
    #[error("No value found for key: {0}")]
    NoValueFound(String),
    #[error("Failed to serialize value: {0}")]
    SerializeError(String),
    #[error("Failed to get value")]
    GetValueError,
    #[error("Failed to deserialize value: {0}")]
    DeserializeError(String),
}
