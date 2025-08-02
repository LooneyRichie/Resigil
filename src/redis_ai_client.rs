use redis::{Commands, Connection, RedisResult};

/// RedisAIClient: Handles connection and interaction with Redis AI.
pub struct RedisAIClient {
    connection: Connection,
}

impl RedisAIClient {
    /// Connect to Redis server at the given URL.
    pub fn connect(url: &str) -> RedisResult<Self> {
        let client = redis::Client::open(url)?;
        let connection = client.get_connection()?;
        Ok(Self { connection })
    }

    /// Store symbolic encoded data in Redis under a given key.
    pub fn store_symbolic(&mut self, key: &str, data: &[u8]) -> RedisResult<()> {
        let _: () = self.connection.set(key, data)?;
        Ok(())
    }

    /// Retrieve symbolic encoded data from Redis by key.
    pub fn get_symbolic(&mut self, key: &str) -> RedisResult<Vec<u8>> {
        self.connection.get(key)
    }

    /// Get a mutable reference to the underlying Redis connection.
    pub fn connection_mut(&mut self) -> &mut redis::Connection {
        &mut self.connection
    }
}
