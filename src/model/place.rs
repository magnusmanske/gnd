use serde::Serialize;

use super::Relation;
use crate::date::GndDate;

/// A geographic entity or place.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub coordinates: Vec<Coordinates>,
    pub date_of_establishment: Option<GndDate>,
    pub abbreviated_name: Option<String>,
    pub relations: Vec<Relation>,
}

/// A WGS84 point in decimal degrees.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Coordinates {
    pub latitude: f64,
    pub longitude: f64,
}
