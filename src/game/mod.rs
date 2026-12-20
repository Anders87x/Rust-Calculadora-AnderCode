//! Nivel compartido por web y escritorio, más simulación nativa independiente de egui.

use serde::{Deserialize, Serialize};

#[cfg(any(feature = "desktop", test))]
pub(crate) mod engine;

const LEVEL: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/level.json"));

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct Point {
    pub(crate) x: u32,
    pub(crate) y: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct Block {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct Patrol {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) min_x: u32,
    pub(crate) max_x: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct Level {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) spawn: Point,
    pub(crate) finish: u32,
    pub(crate) checkpoint: u32,
    pub(crate) platforms: Vec<Block>,
    pub(crate) hazards: Vec<Block>,
    pub(crate) crystals: Vec<Point>,
    pub(crate) enemies: Vec<Patrol>,
}

pub(crate) fn level_one() -> Level {
    // El mismo escenario se incluye en ambos binarios; no requiere red.
    serde_json::from_str(LEVEL).expect("Definición del nivel incorporado inválida")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_level_is_valid() {
        let level = level_one();
        assert_eq!(level.id, 1);
        assert_eq!(level.name, "Ruta del Cobre");
        assert_eq!(level.height, 480);
        assert_eq!(level.crystals.len(), 25);
        assert!(level.spawn.x < level.checkpoint && level.checkpoint < level.finish && level.finish < level.width);
        for rect in level.platforms.iter().chain(level.hazards.iter()) {
            assert!(rect.w > 0 && rect.h > 0 && rect.x + rect.w <= level.width && rect.y + rect.h <= level.height);
        }
        for point in &level.crystals {
            assert!(point.x < level.width && point.y < level.height);
        }
        for patrol in &level.enemies {
            assert!(patrol.min_x <= patrol.x && patrol.x <= patrol.max_x && patrol.max_x + 32 <= level.width);
        }
        for x in [level.spawn.x, level.checkpoint, level.finish] {
            assert!(level.platforms.iter().any(|p| p.y == 402 && p.x <= x && p.x + p.w >= x + 32));
        }
    }
}
