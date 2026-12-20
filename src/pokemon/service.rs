//! Cliente HTTP asíncrono, caché por recurso y reglas de la Pokédex.

use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
    sync::Arc,
    time::{Duration, Instant},
};

use serde::de::DeserializeOwned;
use tokio::sync::{Mutex, OnceCell};

use super::{error::PokemonError, models::*};

const LIMIT: u16 = 150;
const BASE_URL: &str = "https://pokeapi.co/api/v2";
const TYPES: &[&str] = &[
    "normal", "fire", "water", "electric", "grass", "ice", "fighting", "poison",
    "ground", "flying", "psychic", "bug", "rock", "ghost", "dragon", "dark", "steel", "fairy",
];

fn image_url(id: u16) -> String {
    format!("https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon/other/official-artwork/{id}.png")
}

// Las peticiones concurrentes de la misma clave comparten una carga.
// Solo se guardan respuestas válidas; un fallo permite reintentar.
struct Cache<K, V> {
    entries: Mutex<HashMap<K, Arc<OnceCell<V>>>>,
}

impl<K: Eq + Hash, V> Cache<K, V> {
    fn new() -> Self {
        Self { entries: Mutex::new(HashMap::new()) }
    }

    async fn entry(&self, key: K) -> Arc<OnceCell<V>> {
        self.entries.lock().await.entry(key).or_insert_with(|| Arc::new(OnceCell::new())).clone()
    }
}

struct Inner {
    client: reqwest::Client,
    base_url: String,
    list: OnceCell<Vec<PokemonSummary>>,
    types: Cache<String, HashSet<u16>>,
    details: Cache<u16, PokemonDetail>,
}

#[derive(Clone)]
pub(crate) struct PokemonService(Arc<Inner>);

impl PokemonService {
    pub(crate) fn new() -> Result<Self, reqwest::Error> {
        Self::with_base_url(BASE_URL.to_owned())
    }

    fn with_base_url(base_url: String) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("AnderCode-Rust-Pokedex/1.0")
            .build()?;
        Ok(Self(Arc::new(Inner {
            client, base_url, list: OnceCell::new(),
            types: Cache::new(), details: Cache::new(),
        })))
    }

    async fn fetch<T: DeserializeOwned>(&self, path: &str) -> Result<T, PokemonError> {
        let started = Instant::now();
        log::info!("PokéAPI GET /{path}");
        let result = async {
            let response = self.0.client.get(format!("{}/{}", self.0.base_url, path)).send().await?;
            let status = response.status();
            let data = response.error_for_status()?.json::<T>().await?;
            log::info!("PokéAPI /{path}: HTTP {status} ({} ms)", started.elapsed().as_millis());
            Ok::<T, reqwest::Error>(data)
        }.await;
        result.map_err(|error| {
            log::error!("PokéAPI /{path}: {error} ({} ms)", started.elapsed().as_millis());
            unavailable()
        })
    }

    pub(crate) async fn list(&self, query: ListQuery) -> Result<Vec<PokemonSummary>, PokemonError> {
        let kind = query.tipo.trim().to_ascii_lowercase();
        if !kind.is_empty() && !TYPES.contains(&kind.as_str()) {
            return Err(PokemonError::Invalid("Tipo de Pokémon no válido."));
        }
        if query.q.chars().count() > 80 {
            return Err(PokemonError::Invalid("La búsqueda admite hasta 80 caracteres."));
        }

        if self.0.list.get().is_some() { log::debug!("Catálogo servido desde caché"); }
        let all = self.0.list.get_or_try_init(|| async {
            let data: PokemonList = self.fetch("pokemon/?limit=150&offset=0").await?;
            let mut entries: Vec<_> = data.results.into_iter().filter_map(|item| {
                let id = resource_id(&item.url)?;
                (1..=LIMIT).contains(&id).then(|| PokemonSummary {
                    id, name: item.name, image: image_url(id),
                })
            }).collect();
            entries.sort_by_key(|pokemon| pokemon.id);
            if entries.len() != usize::from(LIMIT)
                || !entries.iter().map(|pokemon| pokemon.id).eq(1..=LIMIT)
            {
                log::warn!("PokéAPI devolvió un catálogo incompleto: {} entradas", entries.len());
                return Err(unavailable());
            }
            Ok(entries)
        }).await?;

        let members = if kind.is_empty() {
            None
        } else {
            let cell = self.0.types.entry(kind.clone()).await;
            if cell.get().is_some() { log::debug!("Tipo {kind} servido desde caché"); }
            Some(cell.get_or_try_init(|| async {
                let data: PokemonType = self.fetch(&format!("type/{kind}/")).await?;
                Ok::<_, PokemonError>(data.pokemon.into_iter()
                    .filter_map(|member| resource_id(&member.pokemon.url))
                    .filter(|id| (1..=LIMIT).contains(id))
                    .collect::<HashSet<_>>())
            }).await?.clone())
        };

        Ok(all.iter().filter(|pokemon| matches_query(pokemon, &query.q))
            .filter(|pokemon| members.as_ref().is_none_or(|ids| ids.contains(&pokemon.id)))
            .cloned().collect())
    }

    pub(crate) async fn detail(&self, id: u16) -> Result<PokemonDetail, PokemonError> {
        if !(1..=LIMIT).contains(&id) {
            return Err(PokemonError::NotFound("Solo se incluyen los Pokémon del 1 al 150."));
        }

        let cell = self.0.details.entry(id).await;
        if cell.get().is_some() { log::debug!("Ficha #{id} servida desde caché"); }
        cell.get_or_try_init(|| async {
            let remote: RemotePokemon = self.fetch(&format!("pokemon/{id}/")).await?;
            if remote.id != id {
                return Err(unavailable());
            }
            Ok(PokemonDetail {
                id, name: remote.name, image: image_url(id),
                types: remote.types.into_iter().map(|slot| slot.kind.name).collect(),
                height_m: f32::from(remote.height) / 10.0,
                weight_kg: f32::from(remote.weight) / 10.0,
                base_experience: remote.base_experience,
                abilities: remote.abilities.into_iter().map(|slot| PokemonAbility {
                    name: slot.ability.name, is_hidden: slot.is_hidden,
                }).collect(),
                stats: remote.stats.into_iter().map(|slot| PokemonStat {
                    name: slot.stat.name, base_stat: slot.base_stat,
                }).collect(),
            })
        }).await.cloned()
    }
}

fn unavailable() -> PokemonError {
    PokemonError::Unavailable("PokéAPI no está disponible en este momento. Inténtalo de nuevo.")
}

fn resource_id(url: &str) -> Option<u16> {
    // Se leen los identificadores de las referencias; nunca se solicitan URL externas arbitrarias.
    url.trim_end_matches('/').rsplit('/').next()?.parse().ok()
}

pub(crate) fn matches_query(pokemon: &PokemonSummary, query: &str) -> bool {
    let normalized = query.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return true;
    }
    let number = normalized.trim_start_matches('#');
    if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) {
        return number.parse::<u16>().ok() == Some(pokemon.id);
    }
    let name = normalized.replace('.', "").split_whitespace().collect::<Vec<_>>().join("-");
    !name.is_empty() && pokemon.name.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "web")]
    use axum::{Json, Router, routing::get};
    #[cfg(feature = "web")]
    use serde_json::json;
    #[cfg(feature = "web")]
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn normalizes_search() {
        let entry = PokemonSummary { id: 122, name: "mr-mime".to_owned(), image: image_url(122) };
        assert!(matches_query(&entry, "  MR. MIME  "));
        assert!(matches_query(&entry, "#0122"));
        assert!(!matches_query(&entry, "1"));
        assert!(!matches_query(&entry, "pikachu"));
        assert_eq!(resource_id("https://pokeapi.co/api/v2/pokemon/25/"), Some(25));
        assert_eq!(resource_id("invalid"), None);
    }

    #[cfg(feature = "web")]
    #[tokio::test]
    async fn lists_filters_and_caches_without_internet() {
        let requests = Arc::new(AtomicUsize::new(0));
        let list_count = requests.clone();
        let type_count = requests.clone();
        let detail_count = requests.clone();
        let app = Router::new()
            .route("/pokemon/", get(move || {
                let count = list_count.clone();
                async move {
                    count.fetch_add(1, Ordering::SeqCst);
                    let results: Vec<_> = (1..=150).rev().map(|id| json!({
                        "name": if id == 25 { "pikachu".into() } else { format!("pokemon-{id}") },
                        "url": format!("https://pokeapi.co/api/v2/pokemon/{id}/")
                    })).collect();
                    Json(json!({ "results": results }))
                }
            }))
            .route("/type/electric/", get(move || {
                let count = type_count.clone();
                async move {
                    count.fetch_add(1, Ordering::SeqCst);
                    Json(json!({"pokemon": [
                        {"pokemon":{"name":"pikachu","url":"https://pokeapi.co/api/v2/pokemon/25/"}},
                        {"pokemon":{"name":"raichu","url":"https://pokeapi.co/api/v2/pokemon/26/"}},
                        {"pokemon":{"name":"outside","url":"https://pokeapi.co/api/v2/pokemon/151/"}}
                    ]}))
                }
            }))
            .route("/pokemon/25/", get(move || {
                let count = detail_count.clone();
                async move {
                    count.fetch_add(1, Ordering::SeqCst);
                    Json(json!({"id":25,"name":"pikachu","height":4,"weight":60,
                        "base_experience":112,"types":[{"type":{"name":"electric"}}],
                        "abilities":[{"ability":{"name":"static"},"is_hidden":false}],
                        "stats":[{"stat":{"name":"speed"},"base_stat":90}]}))
                }
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let service = PokemonService::with_base_url(format!("http://{address}")).unwrap();

        let all = service.list(ListQuery::default()).await.unwrap();
        assert_eq!(all.len(), 150);
        assert_eq!(all.first().unwrap().id, 1);
        assert_eq!(all.last().unwrap().id, 150);
        let electric = service.list(ListQuery { q: String::new(), tipo: "electric".into() }).await.unwrap();
        assert_eq!(electric.iter().map(|p| p.id).collect::<Vec<_>>(), vec![25, 26]);
        let filtered = service.list(ListQuery { q: "#025".into(), tipo: "electric".into() }).await.unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "pikachu");

        let detail = service.detail(25).await.unwrap();
        assert_eq!(detail.height_m, 0.4);
        assert_eq!(detail.weight_kg, 6.0);
        assert_eq!(detail.types, vec!["electric"]);
        assert_eq!(detail.stats[0].base_stat, 90);
        assert_eq!(service.detail(25).await.unwrap().name, "pikachu");
        assert!(service.detail(151).await.is_err());
        assert!(service.list(ListQuery { tipo: "no-valido".into(), ..Default::default() }).await.is_err());
        // Comprueba además la serialización y las rutas reales sin depender de Internet.
        let http_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let http_address = http_listener.local_addr().unwrap();
        let router = crate::web::pokemon_test_router(service.clone());
        let http_server = tokio::spawn(async move { axum::serve(http_listener, router).await.unwrap() });
        let client = reqwest::Client::new();
        let url = format!("http://{http_address}/api/pokemon");
        let response: serde_json::Value = client.get(format!("{url}?q=025&tipo=electric"))
            .send().await.unwrap().error_for_status().unwrap().json().await.unwrap();
        assert_eq!(response[0]["id"], 25);
        let response: serde_json::Value = client.get(format!("{url}/25"))
            .send().await.unwrap().error_for_status().unwrap().json().await.unwrap();
        assert_eq!(response["name"], "pikachu");
        assert_eq!(client.get(format!("{url}/151")).send().await.unwrap().status(), reqwest::StatusCode::NOT_FOUND);
        assert_eq!(client.get(format!("{url}?tipo=invalid")).send().await.unwrap().status(), reqwest::StatusCode::BAD_REQUEST);
        assert_eq!(requests.load(Ordering::SeqCst), 3);
        http_server.abort();
        server.abort();
    }
}
