//! Shared by the tests.

use crate::{
    game::{GameSnapshot, MapBounds, MapDetails, Point, PointOfInterest, Position},
    http::{Http, HttpError},
};
use std::{cell::RefCell, collections::HashMap};

const INCHES_PER_METRE: f64 = 39.3700787;

pub fn player() -> GameSnapshot {
    GameSnapshot {
        character_name: "Logan Thackeray".into(),
        map_id: 15,
        race_id: 2,
        profession_id: 1,
        specialization_id: 27,
        ..GameSnapshot::default()
    }
}

/// The real bounds of this map, from /v2/maps.
pub fn queensdale() -> MapDetails {
    let poi = |name: &str, chat_link: &str, x, y| PointOfInterest {
        name: name.into(),
        chat_link: chat_link.into(),
        coordinates: Point::new(x, y),
    };

    MapDetails {
        id: 15,
        name: "Queensdale".into(),
        region_id: Some(4),
        bounds: Some(MapBounds {
            continent_north_west: Point::new(42624.0, 28032.0),
            map_north_west: Point::new(-43008.0, 30720.0),
        }),
        points_of_interest: vec![
            poi("Shire of Beetletun", "[&BPoAAAA=]", 44000.0, 29000.0),
            poi("Claypool", "[&BPgAAAA=]", 43000.0, 28100.0),
        ],
    }
}

pub fn spirit_vale() -> MapDetails {
    MapDetails {
        id: 1062,
        name: "Spirit Vale".into(),
        region_id: Some(10),
        bounds: Some(MapBounds {
            continent_north_west: Point::new(36224.0, 27396.0),
            map_north_west: Point::new(-15360.0, 39936.0),
        }),
        points_of_interest: Vec::new(),
    }
}

/// The Mumble position at a point given in continent coordinates.
pub fn at_continent(map: &MapDetails, x: f64, y: f64, height: f64) -> Position {
    let bounds = map.bounds.unwrap();

    at_inches(
        (x - bounds.continent_north_west.x) * 24.0 + bounds.map_north_west.x,
        bounds.map_north_west.y - (y - bounds.continent_north_west.y) * 24.0,
        height,
    )
}

/// The Mumble position at a point given in inches.
pub fn at_inches(x: f64, y: f64, height: f64) -> Position {
    Position {
        east: x / INCHES_PER_METRE,
        north: y / INCHES_PER_METRE,
        height,
    }
}

/// Answers from a table of URLs and records what was requested.
#[derive(Default)]
pub struct FakeHttp {
    pub responses: RefCell<HashMap<String, Result<String, HttpError>>>,
    pub requests: RefCell<Vec<String>>,
    pub posts: RefCell<Vec<(String, String)>>,
    pub post_error: Option<HttpError>,
}

impl FakeHttp {
    pub fn respond(&self, url: &str, response: Result<&str, HttpError>) {
        self.responses
            .borrow_mut()
            .insert(url.into(), response.map(str::to_owned));
    }

    pub fn request_count(&self) -> usize {
        self.requests.borrow().len()
    }
}

impl Http for FakeHttp {
    fn get(&self, url: &str, _api_key: Option<&str>) -> Result<String, HttpError> {
        self.requests.borrow_mut().push(url.into());

        self.responses
            .borrow()
            .get(url)
            .cloned()
            .unwrap_or(Err(HttpError::Status(404)))
    }

    fn post_json(&self, url: &str, body: &str) -> Result<(), HttpError> {
        self.posts.borrow_mut().push((url.into(), body.into()));
        self.post_error.clone().map_or(Ok(()), Err)
    }
}
