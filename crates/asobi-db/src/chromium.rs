//! The table in which Chromium keeps its cookies. Only read.

use rusqlite::Connection;

/// A cookie as it is stored. `value` is empty where `secret` holds it, encrypted.
pub struct StoredCookie {
    /// ".site.example" counts for what is below it too, "site.example" doesn't.
    pub host: String,
    pub name: String,
    pub value: String,
    pub secret: Vec<u8>,
    pub path: String,
    /// Seconds since 1970. None: until the browser closes.
    pub until: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
}

/// The cookies in Chromium's file, and the version of its tables.
pub fn chromium_cookies(mut file: Vec<u8>) -> crate::Result<(Vec<StoredCookie>, i64)> {
    // A file with a log beside it can't be opened without that. Chromium empties the log when it closes.
    if let Some(ways) = file.get_mut(18..20) {
        ways.fill(1);
    }
    let mut db = Connection::open_in_memory()?;
    db.deserialize_read_exact("main", file.as_slice(), file.len(), true)?;
    let version = db.query_row("SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'version'", [], |row| row.get(0))?;
    // Those with a key belong to one site inside another one.
    let mut asked = db.prepare(
        "SELECT host_key, name, value, encrypted_value, path, expires_utc, has_expires, is_secure, is_httponly FROM cookies WHERE top_frame_site_key = ''",
    )?;
    let found = asked.query_map([], |row| {
        // Chromium counts microseconds since 1601.
        let until = row.get::<_, i64>(5)? / 1_000_000 - 11_644_473_600;
        Ok(StoredCookie {
            host: row.get(0)?,
            name: row.get(1)?,
            value: row.get(2)?,
            secret: row.get(3)?,
            path: row.get(4)?,
            until: row.get::<_, bool>(6)?.then_some(until),
            secure: row.get(7)?,
            http_only: row.get(8)?,
        })
    })?;
    Ok((found.collect::<rusqlite::Result<_>>()?, version))
}
