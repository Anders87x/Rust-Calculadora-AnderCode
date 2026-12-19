//! Punto de entrada de la aplicación web AnderCode.

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    hola_rust::web::run().await
}
