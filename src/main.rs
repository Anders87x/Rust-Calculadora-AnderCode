#![cfg_attr(all(target_os = "windows", not(debug_assertions), not(feature = "console")), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    hola_rust::logging::init();
    log::info!("Iniciando AnderCode Escritorio v{}", env!("CARGO_PKG_VERSION"));
    let result = hola_rust::desktop::run();
    match &result {
        Ok(()) => log::info!("Aplicación cerrada correctamente"),
        Err(error) => log::error!("Error de la aplicación de escritorio: {error}"),
    }
    result
}
