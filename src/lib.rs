//! AnderCode: lógica de negocio compartida y aplicaciones habilitadas por Cargo.

pub mod calculator;

#[cfg(feature = "logging")]
pub mod logging;

#[cfg(feature = "pokeapi")]
mod pokemon;

#[cfg(feature = "ollama")]
mod ollama;

#[cfg(feature = "game")]
mod game;

#[cfg(feature = "desktop")]
pub mod desktop;

#[cfg(feature = "web")]
pub mod web;

