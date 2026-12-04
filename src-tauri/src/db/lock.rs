use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct LockRow {
    pub salt: String,
    pub hash: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockState {
    pub enabled: bool,
    pub locked: bool,
}

pub fn load(conn: &Connection) -> Result<Option<LockRow>, AppError> {
    Ok(conn
        .query_row(
            "SELECT salt, hash FROM app_lock WHERE id = 1 AND enabled = 1",
            [],
            |row| {
                Ok(LockRow {
                    salt: row.get(0)?,
                    hash: row.get(1)?,
                })
            },
        )
        .optional()?)
}

pub fn derive(salt: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(code.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn save(conn: &Connection, salt: &str, hash: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO app_lock(id, salt, hash, enabled) VALUES(1, ?1, ?2, 1) \
         ON CONFLICT(id) DO UPDATE SET salt = excluded.salt, hash = excluded.hash, enabled = 1",
        params![salt, hash],
    )?;
    Ok(())
}

pub fn clear(conn: &Connection) -> Result<(), AppError> {
    conn.execute("DELETE FROM app_lock WHERE id = 1", [])?;
    Ok(())
}

pub fn verify(row: &LockRow, code: &str) -> bool {
    derive(&row.salt, code) == row.hash
}

pub fn validate_code(code: &str) -> Result<(), AppError> {
    let trimmed = code.trim();
    if code != trimmed {
        return Err(AppError::new("bad_lock_code", "口令格式不合法"));
    }
    if trimmed.chars().count() < 4 {
        return Err(AppError::new("bad_lock_code", "口令至少需要 4 位数字"));
    }
    if !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(AppError::new("bad_lock_code", "口令只能包含数字"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_code;

    #[test]
    fn passcode_is_numeric_and_at_least_four_digits() {
        assert!(validate_code("1234").is_ok());
        assert!(validate_code("000000000000").is_ok());

        for code in ["", "123", "12 34", "abcd", "12a4", " 1234", "1234 ", "１２３４"] {
            assert!(validate_code(code).is_err(), "should reject: {code:?}");
        }
    }
}