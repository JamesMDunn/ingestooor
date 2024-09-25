use anyhow::{anyhow, Context, Result};
use borsh::BorshDeserialize;
use bytemuck::Pod;
use solana_sdk::pubkey::Pubkey;

pub struct StepAccountReader<'a> {
    current_index: usize,
    data: &'a [u8],
}

impl<'a> StepAccountReader<'a> {
    pub fn new(data: &'a [u8]) -> StepAccountReader<'a> {
        StepAccountReader {
            current_index: 0,
            data,
        }
    }

    /// Move the current index to a specific position.
    ///
    /// Bounds are not checked.
    pub fn move_index_to(&mut self, index: usize) {
        self.current_index = index;
    }

    /// Advance the current index by `by` bytes.
    ///
    /// The new index is clamped to the length of the data.
    pub fn advance(&mut self, by: usize) {
        self.current_index = self.current_index.saturating_add(by).min(self.data.len());
    }

    /// Rewind the current index by `by` bytes.
    ///
    /// The new index is clamped to 0.
    pub fn rewind(&mut self, by: usize) {
        self.current_index = self.current_index.saturating_sub(by);
    }

    /// Read `count` bytes from the data at the current index.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_bytes(&self, count: usize) -> Result<&'a [u8]> {
        self.data
            .get(self.current_index..self.current_index + count)
            .context("read bytes out of bounds")
    }

    /// Read `count` bytes from the data at the current index and advance the index.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_next_bytes(&mut self, count: usize) -> Result<&'a [u8]> {
        let bytes = self.read_bytes(count)?;
        self.advance(count);
        Ok(bytes)
    }

    /// Reads all bytes from the current index to the end of the data.
    ///
    /// Does not advance the index.
    pub fn read_bytes_to_end_no_advance(&self) -> &'a [u8] {
        &self.data[self.current_index..]
    }

    /// Reads all bytes from the current index to the end of the data and advances the index.
    pub fn read_bytes_to_end(&mut self) -> &'a [u8] {
        let bytes = self.read_bytes_to_end_no_advance();
        self.advance(bytes.len());
        bytes
    }

    /// Reads a little-endian u64 from the data.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_le_u64(&self) -> Result<u64> {
        let bytes = self.read_bytes(8)?;
        Ok(u64::from_le_bytes(bytes.try_into().unwrap()))
    }

    /// Reads a little-endian u64 from the data and advances the index.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_next_le_u64(&mut self) -> Result<u64> {
        let value = self.read_le_u64()?;
        self.advance(8);
        Ok(value)
    }

    /// Reads a single byte from the data.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_single_byte(&self) -> Result<u8> {
        let bytes = self.read_bytes(1)?;
        Ok(bytes[0])
    }

    /// Reads a single byte from the data and advances the index.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_next_single_byte(&mut self) -> Result<u8> {
        let byte = self.read_single_byte()?;
        self.advance(1);
        Ok(byte)
    }

    /// Reads a pubkey from the data.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_pubkey(&self) -> Result<&'a Pubkey> {
        let bytes = self.read_bytes(32)?;
        Ok(bytemuck::from_bytes(bytes))
    }

    /// Reads a pubkey from the data and advances the index.
    ///
    /// Returns an error if the read would go out of bounds.
    pub fn read_next_pubkey(&mut self) -> Result<&'a Pubkey> {
        let pubkey = self.read_pubkey()?;
        self.advance(32);
        Ok(pubkey)
    }

    /// Read a Pod type from the data.
    ///
    /// Returns an error if the read would go out of bounds, or if `bytemuck::try_from_bytes` fails.
    pub fn read_pod_type<T: Pod>(&self) -> Result<&'a T> {
        let bytes = self.read_bytes(std::mem::size_of::<T>())?;
        bytemuck::try_from_bytes(bytes).map_err(|e| anyhow!(e))
    }

    /// Read a Pod type from the data and advance the index.
    ///
    /// Returns an error if the read would go out of bounds, or if `bytemuck::try_from_bytes` fails.
    pub fn read_next_pod_type<T: Pod>(&mut self) -> Result<&'a T> {
        let pod = self.read_pod_type::<T>()?;
        self.advance(std::mem::size_of::<T>());
        Ok(pod)
    }

    /// Read a Borsh-deserializable type from the data.
    ///
    /// Note that this copies the underlying bytes from [current_index..] into a new slice.
    pub fn read_borsh_type<T: BorshDeserialize>(&self) -> Result<T> {
        let mut bytes = self.read_bytes_to_end_no_advance();
        Ok(T::deserialize(&mut bytes)?)
    }

    /// Read a Borsh-deserializable type from the data and advance the index.
    ///
    /// Note that this copies the underlying bytes from [current_index..] into a new slice.
    pub fn read_next_borsh_type<T: BorshDeserialize>(&mut self) -> Result<T> {
        let mut bytes = self.read_bytes_to_end_no_advance();

        let len_before = bytes.len();
        let value = T::deserialize(&mut bytes)?;
        let len_after = bytes.len();

        self.advance(len_before - len_after);
        Ok(value)
    }
}
