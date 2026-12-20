//! Datos, reglas de catálogo y cliente de PokéAPI independientes de las interfaces.

mod error;
mod models;
mod service;

pub(crate) use error::PokemonError;
pub(crate) use models::{ListQuery, PokemonDetail, PokemonSummary};
#[cfg(feature = "web")]
pub(crate) use models::{PokemonAbility, PokemonStat};
pub(crate) use service::PokemonService;
#[cfg(feature = "desktop")]
pub(crate) use service::matches_query;
