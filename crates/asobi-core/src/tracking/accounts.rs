//! Who is logged in at the services. In a file of its own: it must be in no log and no backup.

use super::Service;
use crate::app::{read_json, replace_file};
use crate::{lock, log, Fail};
use asobi_db::now_ms;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) const ACCOUNTS: &str = "accounts.json";

/// Shared with the threads that ask a service, as they may renew a login.
#[derive(Clone)]
pub(super) struct Accounts(Arc<Inside>);

struct Inside {
    file: PathBuf,
    /// By service: `token`, `user`, `ended`, and where a login is renewed, `refresh` and `until`.
    known: Mutex<Value>,
    renewing: Mutex<()>,
}

impl Accounts {
    pub fn new(dir: &Path) -> Accounts {
        let file = dir.join(ACCOUNTS);
        let known = Some(read_json(&file)).filter(Value::is_object).unwrap_or_else(|| json!({}));
        Accounts(Arc::new(Inside { file, known: Mutex::new(known), renewing: Mutex::default() }))
    }

    pub fn get(&self, s: Service) -> Value {
        lock(&self.0.known)[s.key()].clone()
    }

    pub fn token(&self, s: Service) -> Result<String, Fail> {
        let account = self.get(s);
        match account["token"].as_str() {
            _ if account["ended"] == true => Err(Fail::new("login_ended")),
            Some(token) => Ok(token.into()),
            None => Err(Fail::new("not_logged_in")),
        }
    }

    pub fn set(&self, s: Service, account: Value) -> Result<(), Fail> {
        self.save(lock(&self.0.known), s, account)
    }

    fn save(&self, mut known: MutexGuard<Value>, s: Service, account: Value) -> Result<(), Fail> {
        known[s.key()] = account;
        replace_file(&self.0.file, known.to_string().as_bytes()).map_err(|e| {
            log::line(&format!("accounts not saved: {e}"));
            Fail::new("storage")
        })
    }

    /// The service doesn't accept `token` any more. It may be an old one by now.
    pub fn ended(&self, s: Service, token: &str) {
        let known = lock(&self.0.known);
        let mut account = known[s.key()].clone();
        if account["token"] == token && account["ended"] != true {
            log::line(&format!("{}: the login has ended", s.name()));
            account["ended"] = true.into();
            let _ = self.save(known, s, account);
        }
    }

    /// A login that is worth using: another one than `token`, if that is no good or half of its time is over. `renew` asks the service.
    /// One thread at a time does, and the others take what it got.
    pub fn renewed(&self, s: Service, token: &str, refused: bool, renew: impl FnOnce(&str) -> Result<Value, Fail>) -> Result<String, Fail> {
        let old = |account: &Value| account["token"] == token && (refused || account["until"].as_i64().is_some_and(|t| t < now_ms()));
        if !old(&self.get(s)) {
            return self.token(s);
        }
        let _one = lock(&self.0.renewing);
        let account = self.get(s);
        let refresh = match account["refresh"].as_str() {
            Some(refresh) if old(&account) => refresh.to_string(),
            _ if refused && account["token"] == token => return Err(Fail::new("login_ended")),
            _ => return self.token(s),
        };
        match renew(&refresh) {
            Ok(mut new) => {
                let known = lock(&self.0.known);
                // Someone may have logged out in the meantime.
                if known[s.key()]["token"] == token {
                    new["user"] = account["user"].clone();
                    self.save(known, s, new)?;
                    log::line(&format!("{}: the login was renewed", s.name()));
                }
                self.token(s)
            }
            // It is still good for a while.
            Err(fail) if !refused && fail.code != "login_ended" => Ok(token.into()),
            Err(fail) => Err(fail),
        }
    }
}
