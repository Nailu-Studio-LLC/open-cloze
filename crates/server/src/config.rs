//! Settings from environment variables.

use std::path::PathBuf;

use anyhow::{Context, bail};

/// It has no `Debug`: the database URL holds a password.
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    /// Host names, lowercase and without a port, that requests may use.
    pub allowed_hosts: Vec<String>,
    pub content_dir: PathBuf,
    pub audio_dir: PathBuf,
}

impl Config {
    /// Reads the process environment.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// Reads the variables that `var` returns. An empty value counts as unset.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let var = |name| var(name).filter(|value| !value.is_empty());
        let or = |name, default: &str| var(name).unwrap_or_else(|| default.to_owned());

        // No default: a mistake in hosted config must not open the site to everyone.
        match var("AUTH_MODE").as_deref() {
            Some("local") => {}
            Some("google") => bail!("google sign-in is not available yet"),
            Some(_) => bail!("AUTH_MODE must be `local` or `google`"),
            None => bail!("AUTH_MODE is not set. Use AUTH_MODE=local on your own machine"),
        }

        Ok(Self {
            database_url: var("DATABASE_URL").context("DATABASE_URL is not set")?,
            bind_addr: or("BIND_ADDR", "127.0.0.1:8080"),
            allowed_hosts: or("ALLOWED_HOSTS", "localhost,127.0.0.1")
                .split(',')
                .map(|host| host.trim().to_ascii_lowercase())
                .filter(|host| !host.is_empty())
                .collect(),
            content_dir: or("CONTENT_DIR", "content/data").into(),
            audio_dir: or("AUDIO_DIR", "content/audio").into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn read(vars: &[(&str, &str)]) -> anyhow::Result<Config> {
        Config::from_vars(|name| {
            let found = vars.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.to_string())
        })
    }

    fn error(vars: &[(&str, &str)]) -> String {
        read(vars).err().unwrap().to_string()
    }

    const DATABASE: (&str, &str) = ("DATABASE_URL", "postgres://db");
    const LOCAL: (&str, &str) = ("AUTH_MODE", "local");

    #[test]
    fn auth_mode_has_no_default() {
        assert!(error(&[DATABASE]).contains("AUTH_MODE"));
        assert!(error(&[DATABASE, ("AUTH_MODE", "")]).contains("AUTH_MODE"));
        assert!(error(&[DATABASE, ("AUTH_MODE", "Local")]).contains("AUTH_MODE"));
    }

    #[test]
    fn google_is_not_available_yet() {
        assert_eq!(
            error(&[DATABASE, ("AUTH_MODE", "google")]),
            "google sign-in is not available yet"
        );
    }

    #[test]
    fn database_url_is_required() {
        assert!(error(&[LOCAL]).contains("DATABASE_URL"));
    }

    #[test]
    fn the_rest_has_defaults() {
        let config = read(&[LOCAL, DATABASE]).unwrap();
        assert_eq!(config.database_url, "postgres://db");
        assert_eq!(config.bind_addr, "127.0.0.1:8080");
        assert_eq!(config.allowed_hosts, ["localhost", "127.0.0.1"]);
        assert_eq!(config.content_dir, Path::new("content/data"));
        assert_eq!(config.audio_dir, Path::new("content/audio"));
    }

    #[test]
    fn the_defaults_can_be_changed() {
        let config = read(&[
            LOCAL,
            DATABASE,
            ("BIND_ADDR", "0.0.0.0:9000"),
            ("ALLOWED_HOSTS", " Words.test ,,localhost"),
            ("CONTENT_DIR", "/c"),
            ("AUDIO_DIR", "/a"),
        ])
        .unwrap();
        assert_eq!(config.bind_addr, "0.0.0.0:9000");
        assert_eq!(config.allowed_hosts, ["words.test", "localhost"]);
        assert_eq!(config.content_dir, Path::new("/c"));
        assert_eq!(config.audio_dir, Path::new("/a"));
    }
}
