//! Configuración de diagnóstico compartida por los ejecutables AnderCode.

/// Muestra INFO del proyecto y WARN de dependencias por defecto.
/// RUST_LOG puede ampliar, reducir o desactivar estos niveles.
pub fn init() {
    let env = env_logger::Env::default().default_filter_or("warn,hola_rust=info");
    let _ = env_logger::Builder::from_env(env).try_init();
}
