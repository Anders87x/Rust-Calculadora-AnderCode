//! Errores de dominio, sin dependencia de Axum ni egui.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PokemonError {
    Invalid(&'static str),
    NotFound(&'static str),
    Unavailable(&'static str),
}

impl fmt::Display for PokemonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Invalid(message) | Self::NotFound(message) | Self::Unavailable(message) => message,
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for PokemonError {}
