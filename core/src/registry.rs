//! The gw2rpc.info registry: which Discord images exist, and where raid and fractal encounters
//! are. It is shared with the other versions of GW2RPC.

use crate::{
    game::{Point, Position},
    http::{Http, HttpError},
};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

pub const DEFAULT_IMAGE: &str = "default";

const REGISTRY_URL: &str = "https://gw2rpc.info/api/v2/registry";
const BUNDLED: &str = include_str!("../../blishhud/GW2RPC.BlishHud/Data/registry.json");

#[derive(Debug)]
pub struct Registry {
    professions: HashMap<i32, String>,
    races: HashMap<i32, String>,
    elite_specializations: HashMap<i32, String>,
    mounts: HashMap<i32, String>,
    region_images: HashMap<i32, String>,
    map_images: HashMap<i32, String>,
    raids: HashMap<i32, Vec<RaidEncounter>>,
    fractals: HashMap<i32, Fractal>,
    maps_with_own_image: HashSet<i32>,
}

impl Registry {
    /// Loads the live registry, falling back to the copy inside the program.
    pub fn load(http: &dyn Http) -> Self {
        Self::load_live(http).unwrap_or_else(|e| {
            log::warn!("Could not load the GW2RPC registry, using the bundled copy: {e}");
            Self::bundled()
        })
    }

    pub fn load_live(http: &dyn Http) -> Result<Self, HttpError> {
        let json = http.get(REGISTRY_URL, None)?;
        Self::parse(&json).map_err(|e| HttpError::Failed(e.to_string()))
    }

    pub fn bundled() -> Self {
        Self::parse(BUNDLED).expect("the bundled registry is covered by tests")
    }

    fn parse(json: &str) -> serde_json::Result<Self> {
        let document: Document = serde_json::from_str(json)?;
        let mut fractals = HashMap::new();

        for fractal in document.fractals {
            fractals.entry(fractal.id).or_insert(fractal);
        }

        Ok(Self {
            professions: by_id(document.professions),
            races: by_id(document.races),
            elite_specializations: by_id(document.elitespecs),
            mounts: by_id(document.mounts),
            region_images: by_id(document.regions),
            map_images: by_id(document.special),
            raids: by_id(document.raids),
            fractals,
            maps_with_own_image: document.valid.into_iter().collect(),
        })
    }

    pub fn race(&self, id: i32) -> Option<&str> {
        self.races.get(&id).map(String::as_str)
    }

    pub fn mount(&self, id: i32) -> Option<&str> {
        self.mounts.get(&id).map(String::as_str)
    }

    /// The elite specialization's name, or the profession's for core builds.
    pub fn specialization(&self, specialization_id: i32, profession_id: i32) -> Option<&str> {
        self.elite_specializations
            .get(&specialization_id)
            .or_else(|| self.professions.get(&profession_id))
            .map(String::as_str)
    }

    pub fn fractal(&self, map_id: i32) -> Option<&Fractal> {
        self.fractals.get(&map_id)
    }

    /// The encounters of a raid, or nothing if the map is not a raid.
    pub fn raid(&self, map_id: i32) -> Option<&[RaidEncounter]> {
        self.raids.get(&map_id).map(Vec::as_slice)
    }

    pub fn map_image(&self, map_id: i32, region_id: Option<i32>) -> String {
        if let Some(image) = self.map_images.get(&map_id) {
            return image.clone();
        }

        if self.maps_with_own_image.contains(&map_id) {
            return map_id.to_string();
        }

        region_id
            .and_then(|region| self.region_images.get(&region))
            .cloned()
            .unwrap_or_else(|| DEFAULT_IMAGE.into())
    }
}

/// Tolerates stray whitespace in keys, which the published registry does contain.
fn by_id<T>(source: HashMap<String, T>) -> HashMap<i32, T> {
    source
        .into_iter()
        .filter_map(|(key, value)| Some((key.trim().parse().ok()?, value)))
        .collect()
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Document {
    professions: HashMap<String, String>,
    races: HashMap<String, String>,
    elitespecs: HashMap<String, String>,
    mounts: HashMap<String, String>,
    regions: HashMap<String, String>,
    special: HashMap<String, String>,
    raids: HashMap<String, Vec<RaidEncounter>>,
    fractals: Vec<Fractal>,
    valid: Vec<i32>,
}

/// A raid boss or event. Its area is given in continent coordinates.
#[derive(Debug, Deserialize)]
pub struct RaidEncounter {
    pub id: String,
    #[serde(rename = "type")]
    kind: String,
    coord: [f64; 2],
    radius: f64,
    /// If set, the encounter is only active below this height in metres.
    height: Option<f64>,
}

impl RaidEncounter {
    pub fn is_boss(&self) -> bool {
        self.kind == "boss"
    }

    pub fn contains(&self, on_continent: Point, height: f64) -> bool {
        let [x, y] = self.coord;
        on_continent.is_within(self.radius, Point::new(x, y))
            && self.height.is_none_or(|limit| height < limit)
    }
}

#[derive(Debug, Deserialize)]
pub struct Fractal {
    id: i32,
    pub name: String,
    #[serde(default)]
    bosses: Vec<FractalBoss>,
}

impl Fractal {
    pub fn boss_at(&self, position: Position) -> Option<&FractalBoss> {
        self.bosses.iter().find(|boss| boss.contains(position))
    }
}

/// A fractal boss. Its area is given in map coordinates, with an optional floor in metres.
#[derive(Debug, Deserialize)]
pub struct FractalBoss {
    pub name: String,
    coord: Vec<f64>,
    radius: f64,
    height: Option<f64>,
}

impl FractalBoss {
    pub fn image(&self) -> String {
        self.name.replace(['.', ' '], "_").to_lowercase()
    }

    fn contains(&self, position: Position) -> bool {
        let [x, y, ref floor @ ..] = self.coord[..] else {
            return false;
        };

        if !position.to_map().is_within(self.radius, Point::new(x, y)) {
            return false;
        }

        match (floor.first(), self.height) {
            (None, _) => true,
            (Some(floor), Some(height)) => (*floor..=floor + height).contains(&position.height),
            (Some(_), None) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data::at_inches;

    #[test]
    fn bundled_registry_is_complete() {
        let registry = Registry::bundled();

        assert_eq!(registry.race(2), Some("Human"));
        assert_eq!(registry.mount(5), Some("raptor"));
        assert_eq!(registry.specialization(27, 1), Some("Dragonhunter"));
        assert_eq!(registry.specialization(0, 1), Some("Guardian"));
        assert!(!registry.raid(1062).unwrap().is_empty());
        assert!(registry.raid(15).is_none());
    }

    #[test]
    fn map_images_fall_back_to_the_region() {
        let registry = Registry::bundled();

        assert_eq!(registry.map_image(1068, None), "gh_hollow");
        assert_eq!(registry.map_image(15, Some(4)), "15");
        assert_eq!(registry.map_image(99999, Some(2)), "region_ascalon");
        assert_eq!(registry.map_image(99999, Some(11)), "1015"); // published with a stray space
        assert_eq!(registry.map_image(99999, None), "default");
    }

    #[test]
    fn every_fractal_boss_contains_its_center() {
        let registry = Registry::bundled();
        let bosses: Vec<_> = registry.fractals.values().flat_map(|f| &f.bosses).collect();
        assert!(!bosses.is_empty());

        for boss in bosses {
            let height = boss.coord.get(2).copied().unwrap_or_default();
            assert!(
                boss.contains(at_inches(boss.coord[0], boss.coord[1], height)),
                "{}",
                boss.name
            );
        }
    }
}
