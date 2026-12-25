//! Who may use this server, and which projects each person has. Kept in `accounts.sqlite` beside the
//! store, not in it: the store stays a file every OpenBoard app can open.
//!
//! Secrets (sessions, tokens, invites) are 256 random bits and stored as SHA-256 only. Passwords are
//! stored as Argon2id.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use argon2::Argon2;
use argon2::password_hash::rand_core::{OsRng, RngCore};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use openboard_core::CoreError;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const DAY: i64 = 24 * 60 * 60 * 1000;
const SESSION_LIFE: i64 = 180 * DAY;
const INVITE_LIFE: i64 = 7 * DAY;
const MIN_PASSWORD: usize = 8;
const MAX_PASSWORD: usize = 1024;
const MAX_LABELS: usize = 50;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS user (
        id          TEXT PRIMARY KEY,
        name        TEXT NOT NULL UNIQUE,
        password    TEXT NOT NULL,
        admin       INTEGER NOT NULL DEFAULT 0,
        created_at  INTEGER NOT NULL
    );
    -- A browser's session or a tool's token.
    CREATE TABLE IF NOT EXISTS token (
        id          TEXT PRIMARY KEY,
        user_id     TEXT NOT NULL REFERENCES user(id) ON DELETE CASCADE,
        session     INTEGER NOT NULL,
        name        TEXT NOT NULL,
        hash        TEXT NOT NULL UNIQUE,
        created_at  INTEGER NOT NULL,
        used_at     INTEGER,
        expires_at  INTEGER
    );
    -- `project_id` is the store's. `position` is the project's place in this person's sidebar.
    CREATE TABLE IF NOT EXISTS member (
        project_id  TEXT NOT NULL,
        user_id     TEXT NOT NULL REFERENCES user(id) ON DELETE CASCADE,
        owner       INTEGER NOT NULL,
        position    INTEGER NOT NULL,
        PRIMARY KEY (project_id, user_id)
    );
    CREATE INDEX IF NOT EXISTS member_by_user ON member (user_id, position);
    CREATE TABLE IF NOT EXISTS default_label (
        user_id   TEXT NOT NULL REFERENCES user(id) ON DELETE CASCADE,
        position  INTEGER NOT NULL,
        name      TEXT NOT NULL,
        color     TEXT NOT NULL,
        PRIMARY KEY (user_id, position)
    );
    -- Makes an account, or with `user_id` sets that person's password anew.
    CREATE TABLE IF NOT EXISTS invite (
        hash        TEXT PRIMARY KEY,
        user_id     TEXT REFERENCES user(id) ON DELETE CASCADE,
        expires_at  INTEGER NOT NULL
    );
";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub admin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Membership {
    pub project_id: String,
    pub owner: bool,
    /// How many people have the project.
    pub people: i64,
}

#[derive(Debug, Serialize)]
pub struct Member {
    pub name: String,
    pub owner: bool,
}

#[derive(Debug, Serialize)]
pub struct Token {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub used_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefaultLabel {
    pub name: String,
    pub color: String,
}

pub struct Accounts(Mutex<Connection>);

pub fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidInput { message: message.into() }
}

pub fn not_found(what: &str) -> CoreError {
    CoreError::NotFound { id: what.to_string() }
}

/// 256 random bits as hex.
pub fn secret() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hash(secret: &str) -> String {
    Sha256::digest(secret).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Lower case letters, digits, dots, dashes, and underscores: the name goes into History and headers.
fn user_name(name: &str) -> Result<String, CoreError> {
    let name = name.trim().to_lowercase();
    let valid = (1..=32).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-_".contains(&b));
    if valid { Ok(name) } else { Err(invalid("A user name is 1 to 32 letters, digits, dots, dashes, or underscores.")) }
}

fn password_hash(password: &str) -> Result<String, CoreError> {
    let length = password.chars().count();
    if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&length) {
        return Err(invalid(format!("A password has at least {MIN_PASSWORD} characters.")));
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default().hash_password(password.as_bytes(), &salt);
    Ok(hash.map_err(|error| CoreError::Storage { message: error.to_string() })?.to_string())
}

fn password_matches(password: &str, hash: &str) -> bool {
    password.len() <= MAX_PASSWORD * 4
        && PasswordHash::new(hash)
            .is_ok_and(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
}

fn user_row(row: &Row) -> rusqlite::Result<User> {
    Ok(User { id: row.get(0)?, name: row.get(1)?, admin: row.get(2)? })
}

fn failed(error: rusqlite::Error) -> CoreError {
    CoreError::Storage { message: error.to_string() }
}

impl Accounts {
    pub fn open(store_path: &Path) -> Result<Self, CoreError> {
        let path = store_path.with_file_name("accounts.sqlite");
        let db = Connection::open(&path).map_err(failed)?;
        #[cfg(unix)]
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
            .and_then(|()| db.execute_batch(SCHEMA))
            .map_err(failed)?;
        Ok(Self(Mutex::new(db)))
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // ---- people ----

    pub fn is_empty(&self) -> Result<bool, CoreError> {
        self.db().query_row("SELECT NOT EXISTS (SELECT 1 FROM user)", [], |row| row.get(0)).map_err(failed)
    }

    /// The first account, which is the admin's. Refused once there is one.
    pub fn set_up(&self, name: &str, password: &str) -> Result<User, CoreError> {
        let taken = || invalid("This server already has an account. Sign in instead.");
        if !self.is_empty()? {
            return Err(taken());
        }
        let user = User { id: id(), name: user_name(name)?, admin: true };
        let password = password_hash(password)?;
        let made = self
            .db()
            .execute(
                "INSERT INTO user (id, name, password, admin, created_at)
                 SELECT ?1, ?2, ?3, 1, ?4 WHERE NOT EXISTS (SELECT 1 FROM user)",
                params![user.id, user.name, password, now()],
            )
            .map_err(failed)?;
        if made == 1 { Ok(user) } else { Err(taken()) }
    }

    pub fn users(&self) -> Result<Vec<User>, CoreError> {
        let db = self.db();
        let mut query = db.prepare("SELECT id, name, admin FROM user ORDER BY name").map_err(failed)?;
        query.query_map([], user_row).and_then(Iterator::collect).map_err(failed)
    }

    /// The person with this name and password. An unknown name takes as long as a wrong password.
    pub fn sign_in(&self, name: &str, password: &str) -> Result<Option<User>, CoreError> {
        let found = self
            .db()
            .query_row(
                "SELECT id, name, admin, password FROM user WHERE name = ?1",
                [name.trim().to_lowercase()],
                |row| Ok((user_row(row)?, row.get::<_, String>(3)?)),
            )
            .optional()
            .map_err(failed)?;
        let Some((user, hash)) = found else {
            let _ = password_hash("a password of the usual length");
            return Ok(None);
        };
        Ok(password_matches(password, &hash).then_some(user))
    }

    /// Sets a new password and ends every other session. Tools keep their tokens.
    pub fn set_password(&self, user: &User, password: &str, keep: Option<&str>) -> Result<(), CoreError> {
        let password = password_hash(password)?;
        put_password(&self.db(), user, &password, keep)
    }

    /// Projects only this person owned go to the admin with the next `reconcile`.
    pub fn delete_user(&self, admin: &User, user_id: &str) -> Result<(), CoreError> {
        if admin.id == user_id {
            return Err(invalid("You can't remove your own account."));
        }
        match self.db().execute("DELETE FROM user WHERE id = ?1", [user_id]).map_err(failed)? {
            0 => Err(not_found(user_id)),
            _ => Ok(()),
        }
    }

    /// A code for a new account, or for a new password of `user_id`. It works once.
    pub fn invite(&self, user_id: Option<&str>) -> Result<String, CoreError> {
        let code = secret();
        let db = self.db();
        db.execute("DELETE FROM invite WHERE expires_at < ?1", [now()]).map_err(failed)?;
        db.execute(
            "INSERT INTO invite (hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
            params![hash(&code), user_id, now() + INVITE_LIFE],
        )
        .map_err(|_| not_found(user_id.unwrap_or_default()))?;
        Ok(code)
    }

    /// Whose password an invite sets; `Some(None)` for a new account, `None` for no such invite.
    pub fn invited(&self, code: &str) -> Result<Option<Option<User>>, CoreError> {
        self.db()
            .query_row(
                "SELECT u.id, u.name, u.admin FROM invite i LEFT JOIN user u ON u.id = i.user_id
                 WHERE i.hash = ?1 AND i.expires_at > ?2",
                params![hash(code), now()],
                |row| if row.get::<_, Option<String>>(0)?.is_some() { user_row(row).map(Some) } else { Ok(None) },
            )
            .optional()
            .map_err(failed)
    }

    pub fn join(&self, code: &str, name: &str, password: &str) -> Result<User, CoreError> {
        let gone = || invalid("This invite was used or has expired. Ask for a new one.");
        let invited = self.invited(code)?.ok_or_else(gone)?;
        let returning = invited.is_some();
        let user = match invited {
            Some(user) => user,
            None => User { id: id(), name: user_name(name)?, admin: false },
        };
        let password = password_hash(password)?;
        let mut db = self.db();
        let change = db.transaction().map_err(failed)?;
        // First, so that of two people with one invite only one gets in.
        if change.execute("DELETE FROM invite WHERE hash = ?1", [hash(code)]).map_err(failed)? == 0 {
            return Err(gone());
        }
        if returning {
            put_password(&change, &user, &password, None)?;
        } else {
            change
                .execute(
                    "INSERT INTO user (id, name, password, admin, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
                    params![user.id, user.name, password, now()],
                )
                .map_err(|_| invalid(format!("The name {} is taken.", user.name)))?;
        }
        change.commit().map_err(failed)?;
        Ok(user)
    }

    // ---- sessions and tokens ----

    /// A new session (for a browser) or token (for a tool). The secret is only ever answered here.
    pub fn issue(&self, user: &User, name: &str, session: bool) -> Result<String, CoreError> {
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
        if name.is_empty() {
            return Err(invalid("Give the token a name, like the machine it is for."));
        }
        let secret = format!("{}{}", if session { "" } else { "ob_" }, secret());
        let expires = session.then(|| now() + SESSION_LIFE);
        let db = self.db();
        db.execute("DELETE FROM token WHERE expires_at < ?1", [now()]).map_err(failed)?;
        db.execute(
            "INSERT INTO token (id, user_id, session, name, hash, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id(), user.id, session, name, hash(&secret), now(), expires],
        )
        .map_err(failed)?;
        Ok(secret)
    }

    pub fn find(&self, secret: &str, session: bool) -> Result<Option<User>, CoreError> {
        let db = self.db();
        let found = db
            .query_row(
                "SELECT u.id, u.name, u.admin, t.id, t.used_at FROM token t JOIN user u ON u.id = t.user_id
                 WHERE t.hash = ?1 AND t.session = ?2 AND (t.expires_at IS NULL OR t.expires_at > ?3)",
                params![hash(secret), session, now()],
                |row| Ok((user_row(row)?, row.get::<_, String>(3)?, row.get::<_, Option<i64>>(4)?)),
            )
            .optional()
            .map_err(failed)?;
        let Some((user, token, used)) = found else { return Ok(None) };
        // "Last used" is for people; a write per request would be waste.
        if used.is_none_or(|used| now() - used > 60_000) {
            db.execute("UPDATE token SET used_at = ?2 WHERE id = ?1", params![token, now()]).map_err(failed)?;
        }
        Ok(Some(user))
    }

    pub fn tokens(&self, user: &User) -> Result<Vec<Token>, CoreError> {
        let db = self.db();
        let mut query = db
            .prepare(
                "SELECT id, name, created_at, used_at FROM token WHERE user_id = ?1 AND session = 0 ORDER BY created_at DESC",
            )
            .map_err(failed)?;
        query
            .query_map([&user.id], |row| {
                Ok(Token { id: row.get(0)?, name: row.get(1)?, created_at: row.get(2)?, used_at: row.get(3)? })
            })
            .and_then(Iterator::collect)
            .map_err(failed)
    }

    pub fn revoke(&self, user: &User, token_id: &str) -> Result<(), CoreError> {
        let gone = self
            .db()
            .execute("DELETE FROM token WHERE id = ?1 AND user_id = ?2 AND session = 0", params![token_id, user.id])
            .map_err(failed)?;
        if gone == 0 { Err(not_found(token_id)) } else { Ok(()) }
    }

    /// Ends the session or token that holds this secret.
    pub fn forget(&self, secret: &str) -> Result<(), CoreError> {
        self.db().execute("DELETE FROM token WHERE hash = ?1", [hash(secret)]).map(drop).map_err(failed)
    }

    // ---- projects ----

    /// This person's projects, in the order of their sidebar.
    pub fn memberships(&self, user: &User) -> Result<Vec<Membership>, CoreError> {
        let db = self.db();
        let mut query = db
            .prepare(
                "SELECT project_id, owner, (SELECT count(*) FROM member o WHERE o.project_id = m.project_id)
                 FROM member m WHERE user_id = ?1 ORDER BY position, rowid",
            )
            .map_err(failed)?;
        query
            .query_map([&user.id], |row| {
                Ok(Membership { project_id: row.get(0)?, owner: row.get(1)?, people: row.get(2)? })
            })
            .and_then(Iterator::collect)
            .map_err(failed)
    }

    pub fn members(&self, project_id: &str) -> Result<Vec<Member>, CoreError> {
        let db = self.db();
        let mut query = db
            .prepare(
                "SELECT u.name, m.owner FROM member m JOIN user u ON u.id = m.user_id
                 WHERE m.project_id = ?1 ORDER BY m.owner DESC, u.name",
            )
            .map_err(failed)?;
        query
            .query_map([project_id], |row| Ok(Member { name: row.get(0)?, owner: row.get(1)? }))
            .and_then(Iterator::collect)
            .map_err(failed)
    }

    pub fn own(&self, project_id: &str, user: &User) -> Result<(), CoreError> {
        put_member(&self.db(), project_id, &user.id, true).map_err(failed)
    }

    /// Adds someone to a project, or changes what they are there.
    pub fn share(&self, project_id: &str, name: &str, owner: bool) -> Result<(), CoreError> {
        let name = name.trim().to_lowercase();
        let mut db = self.db();
        let change = db.transaction().map_err(failed)?;
        let user: Option<String> = change
            .query_row("SELECT id FROM user WHERE name = ?1", [&name], |row| row.get(0))
            .optional()
            .map_err(failed)?;
        let user = user.ok_or_else(|| invalid(format!("No user {name} on this server. An admin can invite them.")))?;
        put_member(&change, project_id, &user, owner).map_err(failed)?;
        keep_an_owner(&change, project_id)?;
        change.commit().map_err(failed)
    }

    pub fn unshare(&self, project_id: &str, name: &str) -> Result<(), CoreError> {
        let mut db = self.db();
        let change = db.transaction().map_err(failed)?;
        let gone = change
            .execute(
                "DELETE FROM member WHERE project_id = ?1 AND user_id = (SELECT id FROM user WHERE name = ?2)",
                [project_id, &name.trim().to_lowercase()],
            )
            .map_err(failed)?;
        if gone == 0 {
            return Err(not_found(name));
        }
        keep_an_owner(&change, project_id)?;
        change.commit().map_err(failed)
    }

    /// Moves a project to `index` in this person's sidebar, counted among `shown` (the active ones).
    pub fn move_project(&self, user: &User, project_id: &str, index: usize, shown: &[String]) -> Result<(), CoreError> {
        let mut order: Vec<&str> = shown.iter().map(String::as_str).filter(|other| *other != project_id).collect();
        order.insert(index.min(order.len()), project_id);
        let mut db = self.db();
        let change = db.transaction().map_err(failed)?;
        // The rest (archived projects) keep their order after these.
        change
            .execute(
                "UPDATE member SET position = position + ?2 WHERE user_id = ?1",
                params![user.id, order.len() as i64],
            )
            .map_err(failed)?;
        for (position, id) in order.iter().enumerate() {
            change
                .execute(
                    "UPDATE member SET position = ?3 WHERE user_id = ?1 AND project_id = ?2",
                    params![user.id, id, position as i64],
                )
                .map_err(failed)?;
        }
        change.commit().map_err(failed)
    }

    /// Fits the memberships to the projects there are: gone projects lose theirs, and a project
    /// without an owner (an imported one, or one made with the command on the server) gets the first
    /// admin. Answers whether anything changed.
    pub fn reconcile(&self, projects: &[String]) -> Result<bool, CoreError> {
        let mut db = self.db();
        let change = db.transaction().map_err(failed)?;
        let known: Vec<String> = change
            .prepare("SELECT DISTINCT project_id FROM member")
            .and_then(|mut query| query.query_map([], |row| row.get(0))?.collect())
            .map_err(failed)?;
        let mut changed = false;
        for gone in known.iter().filter(|id| !projects.contains(id)) {
            changed |= change.execute("DELETE FROM member WHERE project_id = ?1", [gone]).map_err(failed)? > 0;
        }
        let admin: Option<String> = change
            .query_row("SELECT id FROM user WHERE admin = 1 ORDER BY created_at LIMIT 1", [], |row| row.get(0))
            .optional()
            .map_err(failed)?;
        if let Some(admin) = admin {
            for project in projects {
                if !has_owner(&change, project).map_err(failed)? {
                    put_member(&change, project, &admin, true).map_err(failed)?;
                    changed = true;
                }
            }
        }
        change.commit().map_err(failed)?;
        Ok(changed)
    }

    // ---- labels a new project starts with ----

    pub fn default_labels(&self, user: &User) -> Result<Vec<DefaultLabel>, CoreError> {
        let db = self.db();
        let mut query =
            db.prepare("SELECT name, color FROM default_label WHERE user_id = ?1 ORDER BY position").map_err(failed)?;
        query
            .query_map([&user.id], |row| Ok(DefaultLabel { name: row.get(0)?, color: row.get(1)? }))
            .and_then(Iterator::collect)
            .map_err(failed)
    }

    pub fn set_default_labels(&self, user: &User, labels: &[DefaultLabel]) -> Result<(), CoreError> {
        const COLORS: [&str; 10] =
            ["indigo", "blue", "teal", "green", "yellow", "orange", "red", "pink", "purple", "gray"];
        if labels.len() > MAX_LABELS {
            return Err(invalid(format!("Up to {MAX_LABELS} labels.")));
        }
        let mut names: Vec<String> = Vec::new();
        for label in labels {
            let name = label.name.trim().to_lowercase();
            if name.is_empty() {
                return Err(invalid("A label needs a name."));
            }
            if names.contains(&name) {
                return Err(invalid(format!("There are two labels named {}.", label.name.trim())));
            }
            if !COLORS.contains(&label.color.as_str()) {
                return Err(invalid(format!("'{}' is not a label color.", label.color)));
            }
            names.push(name);
        }
        let mut db = self.db();
        let change = db.transaction().map_err(failed)?;
        change.execute("DELETE FROM default_label WHERE user_id = ?1", [&user.id]).map_err(failed)?;
        for (position, label) in labels.iter().enumerate() {
            change
                .execute(
                    "INSERT INTO default_label (user_id, position, name, color) VALUES (?1, ?2, ?3, ?4)",
                    params![user.id, position as i64, label.name.trim(), label.color],
                )
                .map_err(failed)?;
        }
        change.commit().map_err(failed)
    }

    /// A copy of the accounts for the daily backup, consistent while others write.
    pub fn back_up(&self, to: &Path) -> Result<(), CoreError> {
        self.db().execute("VACUUM INTO ?1", [to.to_string_lossy()]).map(drop).map_err(failed)
    }
}

fn put_password(db: &Connection, user: &User, hashed: &str, keep: Option<&str>) -> Result<(), CoreError> {
    db.execute("UPDATE user SET password = ?2 WHERE id = ?1", params![user.id, hashed])
        .and_then(|_| {
            db.execute(
                "DELETE FROM token WHERE user_id = ?1 AND session = 1 AND hash IS NOT ?2",
                params![user.id, keep.map(hash)],
            )
        })
        .map(drop)
        .map_err(failed)
}

fn put_member(db: &Connection, project_id: &str, user_id: &str, owner: bool) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO member (project_id, user_id, owner, position)
         VALUES (?1, ?2, ?3, (SELECT coalesce(max(position), -1) + 1 FROM member WHERE user_id = ?2))
         ON CONFLICT (project_id, user_id) DO UPDATE SET owner = excluded.owner",
        params![project_id, user_id, owner],
    )
    .map(drop)
}

fn has_owner(db: &Connection, project_id: &str) -> rusqlite::Result<bool> {
    db.query_row("SELECT EXISTS (SELECT 1 FROM member WHERE project_id = ?1 AND owner = 1)", [project_id], |row| {
        row.get(0)
    })
}

/// Inside a transaction that is dropped, and so undone, when this fails.
fn keep_an_owner(db: &Connection, project_id: &str) -> Result<(), CoreError> {
    if has_owner(db, project_id).map_err(failed)? {
        Ok(())
    } else {
        Err(invalid("A project needs an owner. Make someone else an owner first."))
    }
}
