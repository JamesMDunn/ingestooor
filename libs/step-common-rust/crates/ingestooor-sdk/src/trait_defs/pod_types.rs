pub trait RefFromByteRef {
    fn from_bytes(bytes: &[u8]) -> Result<&Self, bytemuck::PodCastError>;
}

impl<T> RefFromByteRef for T
where
    T: bytemuck::Pod,
{
    fn from_bytes(bytes: &[u8]) -> Result<&Self, bytemuck::PodCastError> {
        bytemuck::try_from_bytes(bytes)
    }
}
