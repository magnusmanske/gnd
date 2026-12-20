use serde::Serialize;

use super::{Link, Relation};

/// A family.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Family {
    pub places_of_activity: Vec<Link>,
    pub relations: Vec<Relation>,
}
