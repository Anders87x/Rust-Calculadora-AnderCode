//! DTO públicos y estructuras de entrada de PokéAPI.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct PokemonSummary {
    #[cfg_attr(feature = "web", schema(example = 25))]
    pub id: u16,
    #[cfg_attr(feature = "web", schema(example = "pikachu"))]
    pub name: String,
    pub image: String,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct PokemonStat {
    #[cfg_attr(feature = "web", schema(example = "speed"))]
    pub name: String,
    #[cfg_attr(feature = "web", schema(example = 90))]
    pub base_stat: u16,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct PokemonAbility {
    pub name: String,
    pub is_hidden: bool,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct PokemonDetail {
    pub id: u16,
    pub name: String,
    pub image: String,
    pub types: Vec<String>,
    /// Altura en metros.
    pub height_m: f32,
    /// Peso en kilogramos.
    pub weight_kg: f32,
    pub base_experience: Option<u16>,
    pub abilities: Vec<PokemonAbility>,
    pub stats: Vec<PokemonStat>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct ListQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub tipo: String,
}

#[derive(Deserialize)]
pub(super) struct NamedResource {
    pub name: String,
    pub url: String,
}

#[derive(Deserialize)]
pub(super) struct PokemonList {
    pub results: Vec<NamedResource>,
}

#[derive(Deserialize)]
pub(super) struct TypeMember {
    pub pokemon: NamedResource,
}

#[derive(Deserialize)]
pub(super) struct PokemonType {
    pub pokemon: Vec<TypeMember>,
}

#[derive(Deserialize)]
pub(super) struct Named {
    pub name: String,
}

#[derive(Deserialize)]
pub(super) struct TypeSlot {
    #[serde(rename = "type")]
    pub kind: Named,
}

#[derive(Deserialize)]
pub(super) struct AbilitySlot {
    pub ability: Named,
    pub is_hidden: bool,
}

#[derive(Deserialize)]
pub(super) struct StatSlot {
    pub stat: Named,
    pub base_stat: u16,
}

#[derive(Deserialize)]
pub(super) struct RemotePokemon {
    pub id: u16,
    pub name: String,
    pub types: Vec<TypeSlot>,
    pub height: u16,
    pub weight: u16,
    pub base_experience: Option<u16>,
    pub abilities: Vec<AbilitySlot>,
    pub stats: Vec<StatSlot>,
}
