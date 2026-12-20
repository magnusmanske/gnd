use serde::Serialize;

use super::{ExternalLink, Link, Relation};

/// A subject heading (Schlagwort).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SubjectHeading {
    pub related_terms: Vec<Link>,
    pub broader_terms: Vec<Link>,
    pub narrower_terms: Vec<Link>,
    pub close_matches: Vec<ExternalLink>,
    pub definition: Vec<String>,
    pub relations: Vec<Relation>,
}
