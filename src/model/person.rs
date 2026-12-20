use serde::Serialize;

use super::{Link, Relation};
use crate::date::{GndDate, Period};
use crate::vocab::{Gender, PersonKind};

/// An individualised person ("Tp").
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Person {
    pub kind: PersonKind,
    pub forename: Option<String>,
    pub surname: Option<String>,
    pub gender: Vec<Gender>,
    pub date_of_birth: Option<GndDate>,
    pub date_of_death: Option<GndDate>,
    pub place_of_birth: Option<Link>,
    pub place_of_death: Option<Link>,
    pub places_of_activity: Vec<Link>,
    pub period_of_activity: Option<Period>,
    pub occupations: Vec<Link>,
    pub fields_of_study: Vec<Link>,
    pub affiliations: Vec<Link>,
    pub academic_degrees: Vec<String>,
    pub relations: Vec<Relation>,
}

/// A name placeholder ("Tn"): a name that may stand for several people.
///
/// Only the DNB backend serves these records.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamePlaceholder {
    /// The preferred name, also available as [`crate::Record::preferred_name`].
    pub name: String,
    pub forename: Option<String>,
    pub surname: Option<String>,
}
