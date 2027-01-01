//! Helpers shared by the HTTP tests.

use std::collections::HashSet;

use open_cloze_server::AppState;
use open_cloze_server::config::Config;
use sqlx::PgPool;

/// The configuration for local mode, with `vars` added.
pub fn config(vars: &[(&str, &str)]) -> Config {
    Config::from_vars(|name| {
        let base = [
            ("AUTH_MODE", "local"),
            ("DATABASE_URL", "postgres://unused"),
        ];
        let mut all = vars.iter().chain(&base);
        all.find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    })
    .unwrap()
}

/// A state for requests that never reach the database.
pub fn offline_state(vars: &[(&str, &str)]) -> AppState {
    let pool = PgPool::connect_lazy("postgres://127.0.0.1:1/none").unwrap();
    AppState::new(pool, config(vars), HashSet::new())
}
