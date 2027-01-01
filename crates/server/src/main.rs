use std::io::IsTerminal;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Context;
use open_cloze_server::auth::ensure_local_user;
use open_cloze_server::config::Config;
use open_cloze_server::content::{load_content, load_lexicon};
use open_cloze_server::{AppState, MIGRATOR, app, check_database};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const USAGE: &str = "usage: open-cloze-server <serve|migrate|load-content|openapi>";

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    let command = std::env::args().nth(1);
    match command.as_deref() {
        // Needs no configuration: CI uses it to check the API types.
        Some("openapi") => {
            let json = open_cloze_server::openapi().to_pretty_json()?;
            println!("{json}");
        }
        Some("migrate") => {
            let (_, pool) = start().await?;
            MIGRATOR.run(&pool).await.context("cannot migrate")?;
            tracing::info!("the database is migrated");
        }
        Some("load-content") => {
            let (config, pool) = start().await?;
            check_database(&pool).await?;
            let report = load_content(&pool, &config.content_dir).await?;
            tracing::info!(
                words = report.words,
                sentences = report.sentences,
                retired = report.retired,
                "content loaded"
            );
        }
        Some("serve") => serve().await?,
        _ => {
            eprintln!("{USAGE}");
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Reads the configuration, starts logging and connects to the database.
async fn start() -> anyhow::Result<(Config, PgPool)> {
    // Real environment variables win over the file. The error is not shown,
    // because it can quote a line that holds a password.
    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        anyhow::bail!("cannot read the .env file");
    }
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        // No colour codes in collected logs.
        .with_ansi(std::io::stdout().is_terminal())
        .init();
    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .context("cannot reach the database at DATABASE_URL")?;
    Ok((config, pool))
}

async fn serve() -> anyhow::Result<()> {
    let (config, pool) = start().await?;
    check_database(&pool).await?;
    let lexicon = load_lexicon(&config.content_dir)?;
    ensure_local_user(&pool)
        .await
        .context("cannot create the local user")?;

    let address = config.bind_addr.clone();
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .with_context(|| format!("cannot listen on {address}"))?;
    tracing::info!(%address, auth_mode = "local", "listening");
    axum::serve(listener, app(AppState::new(pool, config, lexicon))).await?;
    Ok(())
}
