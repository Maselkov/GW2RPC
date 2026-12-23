//! What the game reports through Mumble Link, and the geometry of its maps.

use serde::Deserialize;

const INCHES_PER_METRE: f64 = 39.370_078_7;
const INCHES_PER_CONTINENT_UNIT: f64 = 24.0;
const FRACTAL_REGION: u32 = 26;
const WVW_REGION: u32 = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn distance(self, other: Point) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// In metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    pub east: f64,
    pub north: f64,
    pub height: f64,
}

impl Position {
    pub fn to_inches(self) -> Point {
        Point { x: self.east * INCHES_PER_METRE, y: self.north * INCHES_PER_METRE }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub character: String,
    pub map: u32,
    pub race: u32,
    pub profession: u32,
    pub specialization: u32,
    pub mount: u8,
    pub is_commander: bool,
    pub is_in_combat: bool,
    pub position: Position,
}

/// The state of the shared memory that is filled by the game.
#[derive(Clone, Debug)]
pub struct Link {
    /// Changes with every frame while a character is in the world.
    pub tick: u32,
    pub has_focus: bool,
    pub game: Option<Snapshot>,
}

impl Link {
    pub const SIZE: usize = 5460;

    pub fn parse(memory: &[u8; Self::SIZE]) -> Self {
        const IDENTITY: usize = 592;
        const CONTEXT: usize = 1108;

        #[derive(Deserialize)]
        struct Identity {
            name: String,
            profession: u32,
            #[serde(default)]
            spec: u32,
            race: u32,
            #[serde(default)]
            commander: bool,
        }

        let word = |offset: usize| u32::from_le_bytes(memory[offset..offset + 4].try_into().unwrap());
        let metres = |offset| f64::from(f32::from_bits(word(offset)));
        let ui_state = word(CONTEXT + 48);

        let identity: Vec<u16> = memory[IDENTITY..IDENTITY + 512]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|&unit| unit != 0)
            .collect();
        let identity: Option<Identity> = serde_json::from_str(&String::from_utf16_lossy(&identity)).ok();

        Self {
            tick: word(4),
            has_focus: ui_state & 0b1000 != 0,
            game: identity.filter(|identity| !identity.name.is_empty()).map(|identity| Snapshot {
                character: identity.name,
                map: word(CONTEXT + 28),
                race: identity.race,
                profession: identity.profession,
                specialization: identity.spec,
                mount: memory[CONTEXT + 84],
                is_commander: identity.commander,
                is_in_combat: ui_state & 0b100_0000 != 0,
                // Y is the vertical axis.
                position: Position { east: metres(8), height: metres(12), north: metres(16) },
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Poi {
    pub name: String,
    pub chat_link: String,
    /// In continent coordinates.
    pub position: Point,
}

/// The north-west corner of a map in both coordinate systems.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub on_continent: Point,
    /// In inches.
    pub on_map: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub id: u32,
    pub name: String,
    pub region: Option<u32>,
    pub bounds: Option<Bounds>,
    pub pois: Vec<Poi>,
}

impl Map {
    /// Stands in for a map while the API of the game is not available.
    pub fn unknown(id: u32) -> Self {
        Self { id, name: "Tyria".to_owned(), region: None, bounds: None, pois: Vec::new() }
    }

    pub fn is_fractal(&self) -> bool {
        self.region == Some(FRACTAL_REGION)
    }

    pub fn is_wvw(&self) -> bool {
        self.region == Some(WVW_REGION)
    }

    pub fn to_continent(&self, position: Position) -> Option<Point> {
        let Bounds { on_continent, on_map } = self.bounds?;
        let inches = position.to_inches();
        // Map coordinates grow to the north, continent coordinates to the south.
        Some(Point {
            x: on_continent.x + (inches.x - on_map.x) / INCHES_PER_CONTINENT_UNIT,
            y: on_continent.y + (on_map.y - inches.y) / INCHES_PER_CONTINENT_UNIT,
        })
    }

    pub fn closest_poi(&self, position: Position) -> Option<&Poi> {
        let here = self.to_continent(position)?;
        self.pois.iter().min_by(|a, b| a.position.distance(here).total_cmp(&b.position.distance(here)))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn player(map: u32, position: Position) -> Snapshot {
        Snapshot {
            character: "Logan Thackeray".to_owned(),
            map,
            race: 2,
            profession: 1,
            specialization: 27,
            mount: 0,
            is_commander: false,
            is_in_combat: false,
            position,
        }
    }

    pub fn queensdale() -> Map {
        let poi = |name: &str, chat_link: &str, x, y| Poi {
            name: name.into(),
            chat_link: chat_link.into(),
            position: Point { x, y },
        };
        Map {
            id: 15,
            name: "Queensdale".into(),
            region: Some(4),
            bounds: Some(Bounds {
                on_continent: Point { x: 42624.0, y: 28032.0 },
                on_map: Point { x: -43008.0, y: 30720.0 },
            }),
            pois: vec![
                poi("Shire of Beetletun", "[&BPoAAAA=]", 44000.0, 29000.0),
                poi("Claypool", "[&BPgAAAA=]", 43000.0, 28100.0),
            ],
        }
    }

    pub fn spirit_vale() -> Map {
        Map {
            id: 1062,
            name: "Spirit Vale".into(),
            region: Some(10),
            bounds: Some(Bounds {
                on_continent: Point { x: 36224.0, y: 27396.0 },
                on_map: Point { x: -15360.0, y: 39936.0 },
            }),
            pois: vec![],
        }
    }

    pub fn at_continent(map: &Map, x: f64, y: f64, height: f64) -> Position {
        let Bounds { on_continent, on_map } = map.bounds.unwrap();
        at_inches((x - on_continent.x) * 24.0 + on_map.x, on_map.y - (y - on_continent.y) * 24.0, height)
    }

    pub fn at_inches(x: f64, y: f64, height: f64) -> Position {
        Position { east: x / INCHES_PER_METRE, north: y / INCHES_PER_METRE, height }
    }

    pub fn memory(identity: &str, ui_state: u32) -> [u8; Link::SIZE] {
        let mut memory = [0; Link::SIZE];
        let mut write = |offset: usize, bytes: &[u8]| memory[offset..offset + bytes.len()].copy_from_slice(bytes);
        write(4, &77u32.to_le_bytes());
        write(8, &1.5f32.to_le_bytes());
        write(12, &20.0f32.to_le_bytes());
        write(16, &(-3.0f32).to_le_bytes());
        for (index, unit) in identity.encode_utf16().enumerate() {
            write(592 + index * 2, &unit.to_le_bytes());
        }
        write(1108 + 28, &15u32.to_le_bytes());
        write(1108 + 48, &ui_state.to_le_bytes());
        write(1108 + 84, &[5]);
        memory
    }

    #[test]
    fn reads_the_shared_memory() {
        let identity = r#"{"name":"Nèevo","profession":1,"spec":62,"race":4,"map_id":15,"commander":true,"fov":0.8}"#;
        let link = Link::parse(&memory(identity, 0b100_1000));
        assert_eq!((link.tick, link.has_focus), (77, true));
        assert_eq!(
            link.game.unwrap(),
            Snapshot {
                character: "Nèevo".into(),
                map: 15,
                race: 4,
                profession: 1,
                specialization: 62,
                mount: 5,
                is_commander: true,
                is_in_combat: true,
                position: Position { east: 1.5, north: -3.0, height: 20.0 },
            }
        );
    }

    #[test]
    fn copes_with_missing_or_broken_data() {
        for identity in ["", "{", r#"{"name":""}"#, r#"{"name":"","profession":1,"race":1}"#] {
            assert!(Link::parse(&memory(identity, 0)).game.is_none());
        }
    }

    #[test]
    fn finds_the_closest_poi() {
        let map = queensdale();
        assert_eq!(map.closest_poi(at_continent(&map, 43100.0, 28200.0, 0.0)).unwrap().name, "Claypool");
        assert_eq!(map.closest_poi(at_continent(&map, 44100.0, 29200.0, 0.0)).unwrap().name, "Shire of Beetletun");
        assert!(Map::unknown(1).closest_poi(Position::default()).is_none());
    }
}
