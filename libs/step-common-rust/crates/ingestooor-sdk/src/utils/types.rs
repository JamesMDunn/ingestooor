use std::ops::Deref;

use borsh::{BorshDeserialize, BorshSerialize};
use redis::{FromRedisValue, ToRedisArgs};

#[derive(Clone)]
pub struct ImmutableVec<T>(Vec<T>);
impl<T> ImmutableVec<T> {
    pub fn new(vec: Vec<T>) -> Self {
        ImmutableVec(vec)
    }
}
impl<T> Deref for ImmutableVec<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Wrapper for Borsh-serializable types to be used with Redis
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RedisValueBorshWrapper<T: BorshDeserialize + BorshSerialize>(pub T);

impl<T: BorshDeserialize + BorshSerialize> FromRedisValue for RedisValueBorshWrapper<T> {
    #[inline]
    fn from_redis_value(v: &redis::Value) -> redis::RedisResult<Self> {
        if let redis::Value::Data(b) = v {
            let value = T::try_from_slice(b);
            if let Ok(value) = value {
                return Ok(Self(value));
            }
        }

        Err((
            redis::ErrorKind::TypeError,
            "Deserializing from Redis bytes failed",
        )
            .into())
    }
}

#[allow(clippy::unwrap_used)]
impl<T: BorshDeserialize + BorshSerialize> ToRedisArgs for RedisValueBorshWrapper<T> {
    #[inline]
    fn write_redis_args<W>(&self, out: &mut W)
    where
        W: ?Sized + redis::RedisWrite,
    {
        let mut buf = Vec::new();
        self.0.serialize(&mut buf).unwrap();
        out.write_arg(&buf);
    }
}
