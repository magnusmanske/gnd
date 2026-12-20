use serde::Serialize;

use super::{Link, Relation};
use crate::date::GndDate;

/// A corporate body (Körperschaft).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CorporateBody {
    pub place_of_business: Vec<Link>,
    pub date_of_founding: Option<GndDate>,
    pub date_of_termination: Option<GndDate>,
    pub predecessors: Vec<Link>,
    pub successors: Vec<Link>,
    pub members: Vec<Link>,
    pub affiliations: Vec<Link>,
    pub abbreviated_name: Option<String>,
    pub relations: Vec<Relation>,
}

/// A conference or event (Konferenz oder Veranstaltung).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConferenceOrEvent {
    pub places: Vec<Link>,
    pub periods: Vec<crate::date::Period>,
    pub organizers: Vec<Link>,
    pub participants: Vec<Link>,
    pub relations: Vec<Relation>,
}
