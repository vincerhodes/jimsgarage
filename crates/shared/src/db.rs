use std::sync::{Arc, Mutex, PoisonError};

use rand::{rngs::OsRng, RngCore};
use rusqlite::Connection;

#[derive(Clone)]
pub struct SqliteDb(Arc<Mutex<Connection>>);

impl SqliteDb {
    pub fn open(path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000; PRAGMA foreign_keys=ON;",
        )?;
        Ok(Self(Arc::new(Mutex::new(conn))))
    }

    pub fn with<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let mut conn = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        f(&mut conn)
    }
}

pub fn new_id() -> String {
    const ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut random = [0_u8; 24];
    OsRng.fill_bytes(&mut random);

    let mut id = String::with_capacity(25);
    id.push('c');
    id.extend(
        random
            .iter()
            .map(|byte| ALPHABET[(*byte as usize) % ALPHABET.len()] as char),
    );
    id
}

#[cfg(test)]
mod tests {
    use super::new_id;

    #[test]
    fn ids_are_url_safe_and_unique() {
        let first = new_id();
        let second = new_id();
        assert_eq!(first.len(), 25);
        assert!(first.chars().all(|c| c.is_ascii_alphanumeric()));
        assert_ne!(first, second);
    }
}
