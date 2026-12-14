#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-session-manager — desktop session save/restore.
//!
//! Session records: capture running applications, state, and timestamps;
//! serialize to a deterministic line format; restore on next login.
//! Std-only, no placeholder behavior.

use std::fmt;
use std::path::Path;

/// Initialize tracing with SIGMAOS_LOG environment variable support.
/// Defaults to "info" if SIGMAOS_LOG is not set.
pub fn init_tracing() {
    let level = std::env::var("SIGMAOS_LOG").unwrap_or_else(|_| "info".to_string());
    let filter = match tracing_subscriber::EnvFilter::try_from_default_env() {
        Ok(f) => f,
        Err(_) => tracing_subscriber::EnvFilter::new(&level),
    };
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

/// Lifecycle state of a logged-in session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Active,
    Locked,
    Suspended,
    LoggedOut,
}

impl SessionState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Locked => "locked",
            Self::Suspended => "suspended",
            Self::LoggedOut => "logged-out",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "locked" => Some(Self::Locked),
            "suspended" => Some(Self::Suspended),
            "logged-out" => Some(Self::LoggedOut),
            _ => None,
        }
    }
}

/// A saved desktop session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub user: String,
    pub seat: String,
    pub session_type: String, // "wayland", "x11", ...
    pub state: SessionState,
    /// Desktop file IDs of running applications, in launch order.
    pub apps: Vec<String>,
    pub created_unix: u64,
    pub updated_unix: u64,
}

impl Session {
    pub fn new(id: impl Into<String>, user: impl Into<String>) -> Self {
        let now = unix_now();
        Self {
            id: id.into(),
            user: user.into(),
            seat: "seat0".into(),
            session_type: "wayland".into(),
            state: SessionState::Active,
            apps: Vec::new(),
            created_unix: now,
            updated_unix: now,
        }
    }

    /// Record an application launch (dedup, preserves order).
    pub fn track_app(&mut self, desktop_id: impl Into<String>) {
        let id = desktop_id.into();
        if !self.apps.contains(&id) {
            self.apps.push(id);
        }
        self.updated_unix = unix_now();
    }

    /// Transition state; invalid transitions rejected.
    pub fn set_state(&mut self, to: SessionState) -> Result<(), SessionError> {
        use SessionState::*;
        let ok = matches!(
            (self.state, to),
            (Active, Locked)
                | (Active, Suspended)
                | (Active, LoggedOut)
                | (Locked, Active)
                | (Locked, LoggedOut)
                | (Suspended, Active)
                | (Suspended, LoggedOut)
                | (LoggedOut, Active) // re-login on same record
        );
        if !ok {
            return Err(SessionError::BadTransition {
                from: self.state,
                to,
            });
        }
        self.state = to;
        self.updated_unix = unix_now();
        Ok(())
    }

    /// Serialize to the on-disk line format.
    pub fn encode(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("id={}\n", self.id));
        out.push_str(&format!("user={}\n", self.user));
        out.push_str(&format!("seat={}\n", self.seat));
        out.push_str(&format!("type={}\n", self.session_type));
        out.push_str(&format!("state={}\n", self.state.as_str()));
        out.push_str(&format!("created={}\n", self.created_unix));
        out.push_str(&format!("updated={}\n", self.updated_unix));
        out.push_str(&format!("apps={}\n", self.apps.join(",")));
        out
    }

    /// Parse an encoded session record.
    pub fn decode(text: &str) -> Result<Self, SessionError> {
        let mut s = Self::new("", "");
        let mut seen = std::collections::BTreeSet::new();
        for line in text.lines() {
            let (k, v) = line
                .split_once('=')
                .ok_or(SessionError::Malformed(line.into()))?;
            if !seen.insert(k.to_string()) {
                return Err(SessionError::Malformed(format!("duplicate key {k}")));
            }
            match k {
                "id" => s.id = v.into(),
                "user" => s.user = v.into(),
                "seat" => s.seat = v.into(),
                "type" => s.session_type = v.into(),
                "state" => {
                    s.state = SessionState::parse(v)
                        .ok_or(SessionError::Malformed(format!("bad state {v}")))?
                }
                "created" => {
                    s.created_unix = v
                        .parse()
                        .map_err(|_| SessionError::Malformed("bad created".into()))?
                }
                "updated" => {
                    s.updated_unix = v
                        .parse()
                        .map_err(|_| SessionError::Malformed("bad updated".into()))?
                }
                "apps" => {
                    s.apps = if v.is_empty() {
                        Vec::new()
                    } else {
                        v.split(',').map(String::from).collect()
                    }
                }
                _ => return Err(SessionError::Malformed(format!("unknown key {k}"))),
            }
        }
        if s.id.is_empty() || s.user.is_empty() {
            return Err(SessionError::Malformed("missing id/user".into()));
        }
        Ok(s)
    }

    /// Save to `path` atomically (write temp + rename).
    pub fn save(&self, path: &Path) -> Result<(), SessionError> {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.encode()).map_err(SessionError::Io)?;
        std::fs::rename(&tmp, path).map_err(SessionError::Io)
    }

    /// Load from `path`; `Ok(None)` if absent.
    pub fn load(path: &Path) -> Result<Option<Self>, SessionError> {
        match std::fs::read_to_string(path) {
            Ok(t) => Ok(Some(Self::decode(&t)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(SessionError::Io(e)),
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Session-manager errors.
#[derive(Debug)]
pub enum SessionError {
    BadTransition {
        from: SessionState,
        to: SessionState,
    },
    Malformed(String),
    Io(std::io::Error),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadTransition { from, to } => write!(f, "invalid transition {from:?} -> {to:?}"),
            Self::Malformed(m) => write!(f, "malformed session record: {m}"),
            Self::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for SessionError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrange_act_assert_encode_decode_roundtrip() {
        // Arrange
        let mut s = Session::new("sess-1", "alice");
        s.track_app("org.gnome.Terminal.desktop");
        s.track_app("firefox.desktop");
        s.track_app("org.gnome.Terminal.desktop"); // dedup
        s.set_state(SessionState::Locked).unwrap();
        // Act
        let back = Session::decode(&s.encode()).unwrap();
        // Assert
        assert_eq!(s.id, back.id);
        assert_eq!(
            s.apps,
            vec!["org.gnome.Terminal.desktop", "firefox.desktop"]
        );
        assert_eq!(back.state, SessionState::Locked);
    }

    #[test]
    fn save_load_atomic_roundtrip() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("sigmaos-sess-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.ses");
        let mut s = Session::new("sess-2", "bob");
        s.track_app("code.desktop");
        // Act
        s.save(&path).unwrap();
        let loaded = Session::load(&path).unwrap().unwrap();
        // Assert
        assert_eq!(loaded.user, "bob");
        assert_eq!(loaded.apps, vec!["code.desktop"]);
        assert!(!path.with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_returns_none() {
        // Arrange / Act / Assert
        let p = std::env::temp_dir().join("sigmaos-no-such-session-xyz.ses");
        assert_eq!(Session::load(&p).unwrap(), None);
    }

    #[test]
    fn bad_records_and_transitions_rejected() {
        // Arrange / Act / Assert
        assert!(Session::decode("id=x\n").is_err()); // missing user
        assert!(Session::decode("id=x\nuser=y\nstate=bogus\n").is_err());
        let mut s = Session::new("s", "u");
        s.set_state(SessionState::LoggedOut).unwrap();
        assert!(matches!(
            s.set_state(SessionState::Suspended),
            Err(SessionError::BadTransition { .. })
        ));
        assert!(Session::decode(&s.encode().replace("state=", "state=bogus\nstate=")).is_err());
    }
}
pub mod config;
pub mod error;
pub mod file;
pub mod service;
pub mod sigmaprofilemanager;
pub mod sigmasession;
pub mod sigmasessionmanager;
pub mod theme;
pub mod window;
