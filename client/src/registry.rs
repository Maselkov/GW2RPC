//! The registry of gw2rpc.info: which images exist, and where encounters are.

use crate::game::{Point, Position};
use serde::{Deserialize, Deserializer};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;

const BUNDLED: &str = include_str!("../assets/registry.json");

#[derive(Deserialize)]
pub struct Registry {
    #[serde(deserialize_with = "by_id")]
    professions: HashMap<u32, String>,
    #[serde(deserialize_with = "by_id")]
    races: HashMap<u32, String>,
    #[serde(deserialize_with = "by_id")]
    elitespecs: HashMap<u32, String>,
    #[serde(deserialize_with = "by_id")]
    mounts: HashMap<u8, String>,
    #[serde(deserialize_with = "by_id")]
    regions: HashMap<u32, String>,
    #[serde(deserialize_with = "by_id")]
    special: HashMap<u32, String>,
    #[serde(deserialize_with = "by_id")]
    raids: HashMap<u32, Vec<Encounter>>,
    fractals: Vec<Fractal>,
    valid: HashSet<u32>,
}

/// A raid boss or event. Its area is given in continent coordinates.
#[derive(Deserialize)]
pub struct Encounter {
    pub id: String,
    #[serde(rename = "type")]
    kind: String,
    coord: [f64; 2],
    radius: f64,
    /// If set, the encounter is only active below this height in metres.
    height: Option<f64>,
}

#[derive(Deserialize)]
pub struct Fractal {
    id: u32,
    pub name: String,
    #[serde(default)]
    bosses: Vec<FractalBoss>,
}

/// Its area is given in inches, with an optional floor in metres.
#[derive(Deserialize)]
pub struct FractalBoss {
    pub name: String,
    coord: Vec<f64>,
    radius: f64,
    height: Option<f64>,
}

impl Registry {
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }

    /// The copy that is part of the program, in case the website cannot be reached.
    pub fn bundled() -> Self {
        Self::parse(BUNDLED).expect("the bundled registry is checked by a test")
    }

    pub fn race(&self, id: u32) -> Option<&str> {
        self.races.get(&id).map(String::as_str)
    }

    /// The elite specialization, or the profession for core builds.
    pub fn specialization(&self, specialization: u32, profession: u32) -> Option<&str> {
        self.elitespecs.get(&specialization).or_else(|| self.professions.get(&profession)).map(String::as_str)
    }

    pub fn mount(&self, id: u8) -> Option<&str> {
        self.mounts.get(&id).map(String::as_str)
    }

    pub fn fractal(&self, map: u32) -> Option<&Fractal> {
        self.fractals.iter().find(|fractal| fractal.id == map)
    }

    pub fn is_raid(&self, map: u32) -> bool {
        self.raids.contains_key(&map)
    }

    pub fn encounter(&self, map: u32, position: Point, height: f64) -> Option<&Encounter> {
        // Where areas overlap, the more specific one comes last.
        self.raids.get(&map)?.iter().rfind(|encounter| encounter.contains(position, height))
    }

    pub fn map_image(&self, map: u32, region: Option<u32>) -> String {
        if let Some(image) = self.special.get(&map) {
            return image.clone();
        }
        if self.valid.contains(&map) {
            return map.to_string();
        }
        region.and_then(|region| self.regions.get(&region)).cloned().unwrap_or_else(|| "default".to_owned())
    }
}

impl Encounter {
    pub fn is_boss(&self) -> bool {
        self.kind == "boss"
    }

    fn contains(&self, position: Point, height: f64) -> bool {
        position.distance(Point { x: self.coord[0], y: self.coord[1] }) < self.radius
            && self.height.is_none_or(|limit| height < limit)
    }

    /// Turns "voice_and_claw_of_the_fallen" into "Voice And Claw of the Fallen".
    pub fn readable_name(&self) -> String {
        let words = self.id.split('_').filter(|word| !word.is_empty()).map(|word| match word {
            "of" | "the" | "in" => word.to_owned(),
            _ => word[..1].to_uppercase() + &word[1..],
        });
        words.collect::<Vec<_>>().join(" ")
    }
}

impl Fractal {
    pub fn boss(&self, position: Position) -> Option<&FractalBoss> {
        self.bosses.iter().find(|boss| boss.contains(position))
    }
}

impl FractalBoss {
    pub fn image(&self) -> String {
        self.name.replace(['.', ' '], "_").to_lowercase()
    }

    fn contains(&self, position: Position) -> bool {
        let [x, y, floor @ ..] = self.coord.as_slice() else { return false };
        if position.to_inches().distance(Point { x: *x, y: *y }) > self.radius {
            return false;
        }
        match (floor.first(), self.height) {
            (None, _) => true,
            (Some(floor), Some(height)) => (*floor..=floor + height).contains(&position.height),
            (Some(_), None) => false,
        }
    }
}

/// Keys are numbers in quotes, some of them with stray spaces. Others are ignored.
fn by_id<'de, D: Deserializer<'de>, K: FromStr + Eq + std::hash::Hash, V: Deserialize<'de>>(
    deserializer: D,
) -> Result<HashMap<K, V>, D::Error> {
    let entries = HashMap::<String, V>::deserialize(deserializer)?;
    Ok(entries.into_iter().filter_map(|(key, value)| Some((key.trim().parse().ok()?, value))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_bundled_registry() {
        let registry = Registry::bundled();
        assert_eq!(registry.specialization(81, 1), Some("Luminary"));
        assert_eq!(registry.specialization(0, 1), Some("Guardian"));
        assert_eq!(registry.specialization(9999, 9999), None);
        assert_eq!(registry.race(4), Some("Sylvari"));
        assert_eq!(registry.mount(5), Some("raptor"));
        assert_eq!(registry.map_image(15, None), "15");
        assert_eq!(registry.map_image(1068, None), "gh_hollow");
        assert_eq!(registry.map_image(99999, Some(11)), "1015", "its key has a stray space");
        assert_eq!(registry.map_image(99999, None), "default");
    }
}
