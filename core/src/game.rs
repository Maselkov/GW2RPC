//! The state of the game, and the geometry of its maps.

const FRACTAL_REGION: i32 = 26;
const WVW_REGION: i32 = 7;
const INCHES_PER_METRE: f64 = 39.3700787;
const INCHES_PER_CONTINENT_UNIT: f64 = 24.0;

/// A position in map space, in metres, as Mumble Link reports it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Position {
    pub east: f64,
    pub north: f64,
    pub height: f64,
}

impl Position {
    /// Converts to map coordinates, which are in inches.
    pub fn to_map(self) -> Point {
        Point::new(self.east * INCHES_PER_METRE, self.north * INCHES_PER_METRE)
    }
}

/// A two-dimensional point. Its unit depends on where it is used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distance_squared_to(self, other: Point) -> f64 {
        (self.x - other.x).powi(2) + (self.y - other.y).powi(2)
    }

    pub fn is_within(self, radius: f64, center: Point) -> bool {
        self.distance_squared_to(center) <= radius * radius
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Party,
    RaidSquad,
    Squad,
}

/// The party or squad the player is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub kind: GroupKind,
    pub size: u32,
}

impl Group {
    /// How many players fit in.
    pub fn capacity(self) -> u32 {
        match self.kind {
            GroupKind::Party => 5,
            GroupKind::RaidSquad => 10,
            GroupKind::Squad => 50,
        }
    }
}

/// What the game reported at one moment. Ids are the raw Mumble Link values.
#[derive(Debug, Clone, Default)]
pub struct GameSnapshot {
    pub character_name: String,
    pub map_id: i32,
    pub race_id: i32,
    pub profession_id: i32,
    pub specialization_id: i32,
    pub mount_id: i32,
    pub is_commander: bool,
    pub is_in_combat: bool,
    pub position: Position,
    /// Empty when playing alone, or if nothing reports it.
    pub group: Option<Group>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PointOfInterest {
    pub name: String,
    pub chat_link: String,
    pub coordinates: Point,
}

/// Links a map's own coordinate system to that of its continent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapBounds {
    /// North-west corner of the map in continent coordinates.
    pub continent_north_west: Point,
    /// The same corner in map coordinates (inches).
    pub map_north_west: Point,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapDetails {
    pub id: i32,
    pub name: String,
    pub region_id: Option<i32>,
    pub bounds: Option<MapBounds>,
    pub points_of_interest: Vec<PointOfInterest>,
}

impl MapDetails {
    /// Stands in for a map while the Guild Wars 2 API is unavailable.
    pub fn unknown(id: i32) -> Self {
        Self {
            id,
            name: "Tyria".into(),
            region_id: None,
            bounds: None,
            points_of_interest: Vec::new(),
        }
    }

    /// False if the details could not be loaded.
    pub fn is_known(&self) -> bool {
        self.bounds.is_some()
    }

    pub fn is_fractal(&self) -> bool {
        self.region_id == Some(FRACTAL_REGION)
    }

    pub fn is_wvw(&self) -> bool {
        self.region_id == Some(WVW_REGION)
    }

    /// Converts to continent coordinates, or returns nothing if the map's bounds are unknown.
    pub fn to_continent(&self, position: Position) -> Option<Point> {
        let bounds = self.bounds?;
        let in_map = position.to_map();

        // Map coordinates grow to the north, continent coordinates to the south.
        Some(Point::new(
            bounds.continent_north_west.x
                + (in_map.x - bounds.map_north_west.x) / INCHES_PER_CONTINENT_UNIT,
            bounds.continent_north_west.y
                + (bounds.map_north_west.y - in_map.y) / INCHES_PER_CONTINENT_UNIT,
        ))
    }

    pub fn closest_point_of_interest(&self, position: Position) -> Option<&PointOfInterest> {
        let here = self.to_continent(position)?;

        self.points_of_interest.iter().min_by(|a, b| {
            let distance = |poi: &PointOfInterest| poi.coordinates.distance_squared_to(here);
            distance(a).total_cmp(&distance(b))
        })
    }
}

/// Details that need an API key.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AccountDetails {
    pub guild_tag: Option<String>,
    pub region: Option<&'static str>,
}

/// World ids start with 1 in North America and with 2 in Europe.
pub fn region_of_world(world_id: i32) -> Option<&'static str> {
    match world_id / 1000 {
        1 => Some("NA"),
        2 => Some("EU"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_comes_from_the_world_id() {
        assert_eq!(region_of_world(1001), Some("NA"));
        assert_eq!(region_of_world(2206), Some("EU"));
        assert_eq!(region_of_world(0), None);
    }
}
