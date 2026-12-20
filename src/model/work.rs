use serde::Serialize;

use super::{Link, Relation};
use crate::date::Period;

/// A work (Werk).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Work {
    pub first_authors: Vec<Link>,
    pub forms: Vec<Link>,
    pub language_codes: Vec<String>,
    pub date_of_publication: Option<Period>,
    pub preceding_works: Vec<Link>,
    pub related_works: Vec<Link>,
    pub literary_sources: Vec<Link>,
    pub using_instructions: Vec<String>,
    pub relations: Vec<Relation>,
}
