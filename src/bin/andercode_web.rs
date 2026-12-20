//! Punto de entrada de la aplicación web AnderCode.

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    hola_rust::logging::init();
    log::info!("Iniciando AnderCode Web v{}", env!("CARGO_PKG_VERSION"));
    let result = hola_rust::web::run().await;
    if let Err(error) = &result { log::error!("Error del servidor web: {error}"); }
    result
}
