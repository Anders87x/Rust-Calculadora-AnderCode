//! Composición y arranque del servidor web.

mod app;
mod config;
mod docs;
mod modules;
mod shared;

#[cfg(test)]
pub(crate) use modules::pokemon::router as pokemon_test_router;

use config::Config;
use shared::database::Database;

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env();
    let database = Database::initialize(config.database_path.clone())?;
    modules::kanban::initialize(&database)?;
    let pokemon = modules::pokemon::PokemonService::new()?;
    let playground = modules::laboratorio::Playground::new()?;

    let listener = tokio::net::TcpListener::bind(&config.address).await?;
    let address = listener.local_addr()?;
    let ollama = modules::ollama::OllamaService::new(address.ip().is_loopback())?;
    println!("AnderCode Web disponible en http://{address}");
    println!("Base de datos Kanban: {}", config.database_path.display());
    println!("Swagger UI: http://{address}/swagger-ui/");
    println!("Chispa: http://{address}/juego");
    println!("Laboratorio Rust: http://{address}/laboratorio");
    println!("Ollama local: http://{address}/ollama");
    axum::serve(listener, app::router(database, pokemon, playground, ollama)).await?;
    Ok(())
}

