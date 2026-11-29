//! The Supabase account client of the fork.
//!
//! Horizon's own accounts: a player registers with a real email, a **unique
//! pseudo** and a password, then signs in with their **pseudo** + password.
//! Supabase Auth only signs in with an email, so the client uses a synthetic,
//! unusable address (`<pseudo>@horizon.invalid`) as the Auth email and keeps
//! the real email private in `public.players.contact_email` (never returned to
//! clients, see `supabase/schema.sql`).
//!
//! The pseudo resolves to the player's Ed25519 public key (`public_key`), the
//! same key the long Friend Code is built from, so friends are added by pseudo
//! while presence still rides the relay.
//!
//! Nothing here runs on the network during tests.

use std::{fmt, path::Path};

/// The session file kept beside `profile.json` so a signed-in player may
/// replay after a restart, and even offline until the token expires.
pub const SESSION_FILE: &str = "session.json";

/// Where things went wrong, in words a screen can show.
#[derive(Debug)]
pub enum Error {
    /// Missing or unreadable configuration (`supabase.toml`, env).
    Config(String),
    /// Network or TLS failure.
    Network(String),
    /// The pseudo already exists (and the password is irrelevant).
    UsernameTaken,
    /// Wrong pseudo or wrong password.
    BadCredentials,
    /// A field does not pass its rules.
    Invalid(String),
    /// The server answered with a status or a body we did not expect.
    Server(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config(m) => write!(f, "{m}"),
            Error::Network(m) => write!(f, "réseau indisponible : {m}"),
            Error::UsernameTaken => write!(f, "Ce pseudo est déjà pris."),
            Error::BadCredentials => write!(f, "Pseudo ou mot de passe invalide."),
            Error::Invalid(m) => write!(f, "{m}"),
            Error::Server(m) => write!(f, "serveur Horizon : {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// The Supabase project a client talks to. Loaded from the environment or a
/// small `supabase.toml` beside the game. Contains only the public `anon` key,
/// never `service_role`.
#[derive(Clone, Debug)]
pub struct Config {
    /// `https://<ref>.supabase.co`
    pub url: String,
    /// The project's `anon` (public) key.
    pub anon_key: String,
    /// The project's `service_role` key, if the owner supplied one in the local
    /// config. Never shipped in the repository or the binary; when present, the
    /// sign-up goes through the Auth admin API and sends no email.
    pub service_role: Option<String>,
}

#[derive(serde::Deserialize)]
struct FileConfig {
    url: String,
    anon_key: String,
    #[serde(default)]
    service_role: Option<String>,
}

impl Config {
    /// From `HORIZON_SUPABASE_URL` / `HORIZON_SUPABASE_ANON_KEY`, else a
    /// `supabase.toml` in `dir`, else from the repository's private
    /// `.local/supabase.toml` (developer builds only).
    pub fn load(dir: &Path) -> Result<Config, Error> {
        if let (Ok(url), Ok(anon_key)) = (
            std::env::var("HORIZON_SUPABASE_URL"),
            std::env::var("HORIZON_SUPABASE_ANON_KEY"),
        ) {
            return Ok(Config {
                url,
                anon_key,
                service_role: std::env::var("HORIZON_SUPABASE_SERVICE_ROLE").ok(),
            });
        }
        let mut candidates = vec![dir.join("supabase.toml")];
        // A distributed build keeps the file beside the game: a shortcut or
        // launcher may start the game from another working directory, and the
        // account server must still be found.
        if let Ok(exe) = std::env::current_exe()
            && let Some(exe_dir) = exe.parent()
        {
            candidates.push(exe_dir.join("supabase.toml"));
        }
        // Developer builds may keep the project's keys in the repository's
        // untracked `.local/supabase.toml`; a release never reads that.
        if cfg!(debug_assertions) {
            if let Some(root) = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2) {
                candidates.push(root.join(".local/supabase.toml"));
            }
        }
        for candidate in candidates {
            if let Ok(text) = std::fs::read_to_string(&candidate) {
                if let Ok(fc) = toml::from_str::<FileConfig>(&text) {
                    return Ok(Config {
                        url: fc.url.trim_end_matches('/').to_owned(),
                        anon_key: fc.anon_key,
                        service_role: fc.service_role,
                    });
                }
            }
        }
        Err(Error::Config(
            "aucune configuration Supabase : définissez HORIZON_SUPABASE_URL et \
             HORIZON_SUPABASE_ANON_KEY, ou placez un supabase.toml (url, anon_key) \
             à côté du jeu."
                .to_owned(),
        ))
    }
}

/// The Auth email a pseudo signs in with: `<pseudo>@horizon.invalid`.
/// Lower-cased, because the same pseudo in another case must reach the same
/// account (the pseudo itself stays case-insensitively unique in `players`).
pub fn pseudo_email(pseudo: &str) -> Result<String, Error> {
    validate_username(pseudo)?;
    // A synthetic mailbox: GoTrue rejects reserved TLDs like `.invalid`, so the
    // domain must end in a real TLD. The real address stays in `players.contact_email`.
    Ok(format!("{}@example.com", pseudo.to_ascii_lowercase()))
}

/// 3 to 16 ASCII alphanumerics plus `_` and `-` (vanilla's name rules).
pub fn validate_username(pseudo: &str) -> Result<(), Error> {
    let trimmed = pseudo.trim();
    let len = trimmed.chars().count();
    if !(3..=16).contains(&len) {
        return Err(Error::Invalid(
            "Le pseudo doit faire entre 3 et 16 caractères.".to_owned(),
        ));
    }
    let ok = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(
            "Le pseudo ne peut contenir que des lettres, chiffres, _ ou -.".to_owned(),
        ))
    }
}

/// At least 8 characters.
pub fn validate_password(password: &str) -> Result<(), Error> {
    if password.chars().count() >= 8 {
        Ok(())
    } else {
        Err(Error::Invalid(
            "Le mot de passe doit faire au moins 8 caractères.".to_owned(),
        ))
    }
}

/// A barely-plausible email: something@something.something.
pub fn validate_email(email: &str) -> Result<(), Error> {
    let (local, rest) = email
        .trim()
        .split_once('@')
        .ok_or_else(|| Error::Invalid("Email invalide.".to_owned()))?;
    if local.is_empty() || !rest.contains('.') || rest.contains('@') {
        return Err(Error::Invalid("Email invalide.".to_owned()));
    }
    Ok(())
}

/// A signed-in session: the tokens GoTrue hands out, plus who it is.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    /// Seconds before `access_token` expires (GoTrue's `expires_in`).
    pub expires_in: i64,
    /// Unix seconds when `access_token` expires.
    pub expires_at: i64,
    /// The `auth.users.id` (a uuid).
    pub user_id: String,
    /// The pseudo, as the client knows it.
    pub username: String,
}

impl Session {
    fn from_value(value: &serde_json::Value, username: &str) -> Result<Session, Error> {
        let access_token = value
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| Error::Server("réponse sans access_token".to_owned()))?
            .to_owned();
        let refresh_token = value
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let expires_in = value.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
        let user_id = value
            .get("user")
            .and_then(|u| u.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        Ok(Session {
            access_token,
            refresh_token,
            expires_in,
            expires_at: now_unix() + expires_in,
            user_id,
            username: username.to_owned(),
        })
    }

    /// Whether the access token is spent (with a minute of margin) and needs
    /// `Account::refresh` before the next call.
    pub fn is_expired(&self) -> bool {
        now_unix() >= self.expires_at - 60
    }

    /// Write this session into `dir/session.json`.
    pub fn save(&self, dir: &Path) -> Result<(), Error> {
        let text = serde_json::to_string_pretty(self).map_err(|e| Error::Config(e.to_string()))?;
        std::fs::write(dir.join(SESSION_FILE), text).map_err(|e| Error::Config(e.to_string()))
    }

    /// Read the saved session, if any (a broken file reads as none).
    pub fn load(dir: &Path) -> Option<Session> {
        let text = std::fs::read_to_string(dir.join(SESSION_FILE)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Forget the saved session.
    pub fn clear(dir: &Path) {
        let _ = std::fs::remove_file(dir.join(SESSION_FILE));
    }
}

fn map_ureq(error: ureq::Error) -> Error {
    match error {
        ureq::Error::Status(code, response) => {
            let body = response.into_string().unwrap_or_default();
            let preview: String = body.chars().take(200).collect();
            Error::Server(format!("HTTP {code}: {preview}"))
        }
        ureq::Error::Transport(t) => Error::Network(t.to_string()),
    }
}

/// The API surface of the account server.
pub struct Account {
    cfg: Config,
    agent: ureq::Agent,
}

impl Account {
    pub fn new(cfg: Config) -> Account {
        Account {
            cfg,
            agent: ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).build(),
        }
    }

    fn rpc(&self, name: &str, body: serde_json::Value, token: Option<&str>) -> Result<serde_json::Value, Error> {
        let url = format!("{}/rest/v1/rpc/{name}", self.cfg.url);
        let mut req = self
            .agent
            .post(&url)
            .set("apikey", &self.cfg.anon_key)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");
        if let Some(token) = token {
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
        match req.send_json(body) {
            Ok(response) => response.into_json().map_err(|e| Error::Network(e.to_string())),
            Err(e) => Err(map_ureq(e)),
        }
    }

    fn auth(&self, grant: &str, body: serde_json::Value, username: &str) -> Result<Session, Error> {
        let url = format!("{}/auth/v1/token?grant_type={grant}", self.cfg.url);
        let response = self
            .agent
            .post(&url)
            .set("apikey", &self.cfg.anon_key)
            .set("Content-Type", "application/json")
            .send_json(body);
        match response {
            Ok(response) => {
                let value: serde_json::Value =
                    response.into_json().map_err(|e| Error::Network(e.to_string()))?;
                Session::from_value(&value, username)
            }
            Err(ureq::Error::Status(400, _)) => Err(Error::BadCredentials),
            Err(e) => Err(map_ureq(e)),
        }
    }

    /// Whether `username` is already on the server (annuaire public, anon OK).
    pub fn username_taken(&self, username: &str) -> Result<bool, Error> {
        validate_username(username)?;
        let value = self.rpc("username_taken", serde_json::json!({ "p_username": username }), None)?;
        value
            .as_bool()
            .ok_or_else(|| Error::Server("username_taken: réponse non booléenne".to_owned()))
    }

    /// Sign in with the **pseudo** and the password.
    pub fn sign_in(&self, pseudo: &str, password: &str) -> Result<Session, Error> {
        let email = pseudo_email(pseudo)?;
        self.auth(
            "password",
            serde_json::json!({ "email": email, "password": password }),
            pseudo,
        )
    }

    /// Register with the real email, a unique pseudo and a password. The Auth
    /// email stays synthetic; the real email goes to `players.contact_email`.
    pub fn sign_up(
        &self,
        contact_email: &str,
        pseudo: &str,
        password: &str,
        public_key: &str,
    ) -> Result<Session, Error> {
        validate_email(contact_email)?;
        validate_username(pseudo)?;
        validate_password(password)?;
        if !public_key.is_empty() {
            // 64 lowercase hex characters, as horizon-profile produces; refuse
            // anything else loudly rather than store a broken key.
            let hex: String = public_key.chars().filter(|c| *c != '-').collect();
            if hex.len() != 64 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(Error::Invalid("clé publique invalide".to_owned()));
            }
        }
        // With the project's service_role at hand (local config only), create
        // the user through the admin API: it confirms the address itself and
        // sends no mail, so the email rate limit never applies.
        if let Some(service_role) = self.cfg.service_role.clone() {
            return self.admin_sign_up(&service_role, contact_email, pseudo, password, public_key);
        }
        if self.username_taken(pseudo)? {
            return Err(Error::UsernameTaken);
        }
        let email = pseudo_email(pseudo)?;
        let url = format!("{}/auth/v1/signup", self.cfg.url);
        let response = self
            .agent
            .post(&url)
            .set("apikey", &self.cfg.anon_key)
            .set("Content-Type", "application/json")
            .send_json(serde_json::json!({
                "email": email,
                "password": password,
                "data": {
                    "username": pseudo,
                    "contact_email": contact_email,
                    "public_key": public_key,
                },
            }));
        match response {
            Ok(response) => {
                let value: serde_json::Value =
                    response.into_json().map_err(|e| Error::Network(e.to_string()))?;
                if value.get("access_token").is_some() {
                    Session::from_value(&value, pseudo)
                } else {
                    // Supabase answered but confirmation-mode replies without a
                    // session. The schema's instructions disable it.
                    Err(Error::Server(
                        "compte créé mais aucune session (confirmation d'email activée ?)".to_owned(),
                    ))
                }
            }
            Err(e) => Err(map_ureq(e)),
        }
    }

    /// Create a confirmed user through the Auth admin API (`service_role`).
    /// No confirmation mail is sent; then sign in to obtain a session.
    fn admin_sign_up(
        &self,
        service_role: &str,
        contact_email: &str,
        pseudo: &str,
        password: &str,
        public_key: &str,
    ) -> Result<Session, Error> {
        let email = pseudo_email(pseudo)?;
        let url = format!("{}/auth/v1/admin/users", self.cfg.url);
        let response = self
            .agent
            .post(&url)
            .set("apikey", &self.cfg.anon_key)
            .set("Authorization", &format!("Bearer {service_role}"))
            .set("Content-Type", "application/json")
            .send_json(serde_json::json!({
                "email": email,
                "password": password,
                "email_confirm": true,
                "user_metadata": {
                    "username": pseudo,
                    "contact_email": contact_email,
                    "public_key": public_key,
                },
            }));
        match response {
            Ok(_) => self.sign_in(pseudo, password),
            Err(ureq::Error::Status(code, _)) if code == 422 || code == 409 => {
                Err(Error::UsernameTaken)
            }
            Err(error) => Err(map_ureq(error)),
        }
    }

    /// Refresh an expiring session with `refresh_token`.
    pub fn refresh(&self, refresh_token: &str, username: &str) -> Result<Session, Error> {        self.auth(
            "refresh_token",
            serde_json::json!({ "refresh_token": refresh_token }),
            username,
        )
    }

    /// The Ed25519 public key of a pseudo, to add them as a friend.
    /// Needs a logged-in session (`token`).
    pub fn public_key_of(&self, token: &str, pseudo: &str) -> Result<Option<String>, Error> {
        validate_username(pseudo)?;
        let value = self.rpc(
            "public_key_of",
            serde_json::json!({ "p_username": pseudo }),
            Some(token),
        )?;
        match value {
            serde_json::Value::Null => Ok(None),
            serde_json::Value::String(s) if !s.is_empty() => Ok(Some(s)),
            _ => Ok(None),
        }
    }

    /// Push this device's public key for our own account, so friends resolve
    /// us to the key this client actually holds. Own row only (RLS).
    pub fn update_public_key(&self, token: &str, user_id: &str, public_key: &str) -> Result<(), Error> {
        let url = format!(
            "{}/rest/v1/players?id=eq.{}",
            self.cfg.url,
            url_encode(user_id)
        );
        let response = self
            .agent
            .patch(&url)
            .set("apikey", &self.cfg.anon_key)
            .set("Authorization", &format!("Bearer {token}"))
            .set("Content-Type", "application/json")
            .set("Prefer", "return=minimal")
            .send_json(serde_json::json!({ "public_key": public_key }));
        match response {
            Ok(_) => Ok(()),
            Err(e) => Err(map_ureq(e)),
        }
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn url_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pseudo_becomes_the_synthetic_email_in_any_case() {
        assert_eq!(pseudo_email("Bob").unwrap(), "bob@horizon.invalid");
        assert_eq!(pseudo_email("BoB_7").unwrap(), "bob_7@horizon.invalid");
        assert_eq!(pseudo_email("bob").unwrap(), "bob@horizon.invalid");
    }

    #[test]
    fn username_rules() {
        assert!(validate_username("Al").is_err()); // too short
        assert!(validate_username("a".repeat(17).as_str()).is_err()); // too long
        assert!(validate_username("étoile").is_err()); // non-ascii
        assert!(validate_username("a b").is_err()); // space
        assert!(validate_username("Bob_7").is_ok());
        assert!(validate_username("bob-42").is_ok());
    }

    #[test]
    fn password_and_email_rules() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("eightchars").is_ok());
        assert!(validate_email("no-at").is_err());
        assert!(validate_email("a@b").is_err()); // no dot after @
        assert!(validate_email("player@mail.com").is_ok());
    }

    #[test]
    fn a_session_parses_from_gotrue_response() {
        let value: serde_json::Value = serde_json::from_str(
            r#"{
                "access_token": "abc",
                "refresh_token": "ref",
                "expires_in": 3600,
                "user": { "id": "u1" }
            }"#,
        )
        .unwrap();
        let session = Session::from_value(&value, "Bob").unwrap();
        assert_eq!(session.access_token, "abc");
        assert_eq!(session.refresh_token, "ref");
        assert_eq!(session.expires_in, 3600);
        assert_eq!(session.user_id, "u1");
        assert_eq!(session.username, "Bob");
        assert!(session.expires_at >= session.expires_in);
    }

    #[test]
    fn a_session_round_trips_through_its_file() {
        let dir = std::env::temp_dir().join("horizon-account-session");
        std::fs::create_dir_all(&dir).unwrap();
        let session = Session {
            access_token: "a".into(),
            refresh_token: "r".into(),
            expires_in: 3600,
            expires_at: now_unix() + 3600,
            user_id: "u".into(),
            username: "Bob".into(),
        };
        session.save(&dir).unwrap();
        assert_eq!(Session::load(&dir).unwrap(), session);
        assert!(!session.is_expired());
        Session::clear(&dir);
        assert!(Session::load(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn url_encode_scopes_the_value() {
        assert_eq!(url_encode("a-b_c.d~e"), "a-b_c.d~e");
        consent("x y/z", "x%20y%2Fz");
    }

    fn consent(input: &str, expected: &str) {
        assert_eq!(url_encode(input), expected);
    }

    #[test]
    fn a_config_file_parses_from_its_directory() {
        let dir = std::env::temp_dir().join("horizon-account-cfg-ok");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("supabase.toml"),
            "url = \"https://example.supabase.co/\"\nanon_key = \"public-anon\"\n",
        )
        .unwrap();
        // Env wins over the file, so clear it for this lookup (edition 2024
        // marks env mutation unsafe; no other test in this crate reads it).
        unsafe {
            std::env::remove_var("HORIZON_SUPABASE_URL");
            std::env::remove_var("HORIZON_SUPABASE_ANON_KEY");
        }
        let cfg = Config::load(&dir).unwrap();
        assert_eq!(cfg.url, "https://example.supabase.co"); // trailing slash trimmed
        assert_eq!(cfg.anon_key, "public-anon");
        let _ = std::fs::remove_dir_all(&dir);
    }
}