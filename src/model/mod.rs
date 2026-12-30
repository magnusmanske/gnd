use std::fmt;

use serde::Serialize;

use crate::client::Backend;
use crate::error::Error;
use crate::id::GndId;
use crate::vocab::{Authority, DescriptionLevel, EntityCategory, EntityType, RelationKind};

mod corporate;
mod family;
mod person;
mod place;
mod subject;
mod work;

pub use corporate::{ConferenceOrEvent, CorporateBody};
pub use family::Family;
pub use person::{NamePlaceholder, Person};
pub use place::{Coordinates, Place};
pub use subject::SubjectHeading;
pub use work::Work;

/// A link to another GND record.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub id: GndId,
    /// Present for lobid (which resolves labels), absent for DNB.
    pub label: Option<String>,
}

/// A name with an optional BCP 47 language tag.
///
/// GND variant names can carry language tags (for example `ja` or `und-Kana`
/// for original-script names). Untagged names have `language: None`.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct LocalizedName {
    pub name: String,
    pub language: Option<String>,
}

impl LocalizedName {
    /// Creates a name with an optional language tag.
    #[must_use]
    pub fn new(name: impl Into<String>, language: Option<String>) -> Self {
        Self {
            name: name.into(),
            language,
        }
    }

    /// The name text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }

    /// Whether this name may be used for `language`.
    ///
    /// Untagged names always match. Tagged names match when their primary
    /// language subtag equals `language` case-insensitively, so `de-DE`
    /// matches `de` but `ja` and `und-Kana` do not.
    #[must_use]
    pub fn matches_language(&self, language: &str) -> bool {
        match &self.language {
            None => true,
            Some(tag) => tag
                .split('-')
                .next()
                .is_some_and(|primary| primary.eq_ignore_ascii_case(language)),
        }
    }
}

impl fmt::Display for LocalizedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl AsRef<str> for LocalizedName {
    fn as_ref(&self) -> &str {
        &self.name
    }
}

impl PartialEq<str> for LocalizedName {
    fn eq(&self, other: &str) -> bool {
        self.name == other
    }
}

impl PartialEq<&str> for LocalizedName {
    fn eq(&self, other: &&str) -> bool {
        self.name == *other
    }
}

impl PartialEq<String> for LocalizedName {
    fn eq(&self, other: &String) -> bool {
        self.name == *other
    }
}

/// A link to an external authority record.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExternalLink {
    pub authority: Option<Authority>,
    pub url: String,
}

/// A GND subject category (GND-Systematik notation).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubjectCategory {
    pub notation: String,
    pub label: Option<String>,
}

/// A directed relationship to another GND record.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Relation {
    pub kind: RelationKind,
    pub target: Link,
}

/// Record metadata from `describedBy`.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct RecordMeta {
    pub created: Option<String>,
    pub modified: Option<String>,
    pub description_level: Option<DescriptionLevel>,
    pub license: Option<String>,
}

/// A complete, validated GND record.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Record {
    /// The canonical ID (after merged IDs have been followed).
    pub id: GndId,
    /// IDs that have been merged into this record.
    pub deprecated_ids: Vec<GndId>,
    /// Entity types, most specific first.
    pub types: Vec<EntityType>,
    pub preferred_name: String,
    pub variant_names: Vec<LocalizedName>,
    pub same_as: Vec<ExternalLink>,
    pub wikipedia: Vec<String>,
    pub homepage: Vec<String>,
    /// Raw geographic area codes such as `"XA-DE"`.
    pub geographic_area_codes: Vec<String>,
    pub subject_categories: Vec<SubjectCategory>,
    pub biographical_info: Vec<String>,
    pub meta: RecordMeta,
    /// The backend that served this record.
    pub source: Backend,
    pub entity: Entity,
}

impl Record {
    /// Parses a lobid-gnd JSON record.
    ///
    /// This is the same code path used by the network client, so fixtures and
    /// bulk dumps behave identically.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Json`] for malformed JSON and [`Error::Parse`] when
    /// required fields are missing or invalid.
    pub fn from_lobid_json(json: &str) -> Result<Self, Error> {
        crate::backend::lobid::parse_json(json)
    }

    /// Parses a DNB Turtle record.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Rdf`] for malformed Turtle and [`Error::Parse`] when
    /// required fields are missing or invalid.
    #[cfg(feature = "dnb")]
    pub fn from_dnb_turtle(turtle: &str) -> Result<Self, Error> {
        crate::backend::dnb::parse_turtle(turtle)
    }

    /// The coarse category of this record.
    #[must_use]
    pub fn category(&self) -> EntityCategory {
        self.entity.category()
    }

    /// Whether this is a person record, individualised or a name placeholder.
    #[must_use]
    pub fn is_person(&self) -> bool {
        matches!(self.entity, Entity::Person(_) | Entity::NamePlaceholder(_))
    }

    /// Whether `id` was merged into this record.
    #[must_use]
    pub fn was_merged_from(&self, id: &GndId) -> bool {
        self.deprecated_ids.contains(id)
    }
}

/// The entity-specific part of a record.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Entity {
    Person(Person),
    NamePlaceholder(NamePlaceholder),
    Family(Family),
    CorporateBody(CorporateBody),
    ConferenceOrEvent(ConferenceOrEvent),
    Place(Place),
    Work(Work),
    SubjectHeading(SubjectHeading),
}

impl Entity {
    /// The coarse category of this entity.
    #[must_use]
    pub fn category(&self) -> EntityCategory {
        match self {
            Self::Person(_) | Self::NamePlaceholder(_) => EntityCategory::Person,
            Self::Family(_) => EntityCategory::Family,
            Self::CorporateBody(_) => EntityCategory::CorporateBody,
            Self::ConferenceOrEvent(_) => EntityCategory::ConferenceOrEvent,
            Self::Place(_) => EntityCategory::Place,
            Self::Work(_) => EntityCategory::Work,
            Self::SubjectHeading(_) => EntityCategory::SubjectHeading,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_name_implements_text_conversions() {
        let name = LocalizedName::new("Manske, Magnus", None);
        assert_eq!(name.as_str(), "Manske, Magnus");
        assert_eq!(name.as_ref(), "Manske, Magnus");
        assert_eq!(name.to_string(), "Manske, Magnus");
        assert_eq!(name, "Manske, Magnus");
        let owned = String::from("Manske, Magnus");
        assert_eq!(name, owned);
        assert!(<LocalizedName as PartialEq<str>>::eq(
            &name,
            "Manske, Magnus"
        ));
        assert!(name != "Other");
    }

    #[test]
    fn localized_name_matches_languages() {
        let untagged = LocalizedName::new("Name", None);
        assert!(untagged.matches_language("de"));
        assert!(untagged.matches_language("ja"));

        let german = LocalizedName::new("Name", Some("de-DE".to_owned()));
        assert!(german.matches_language("DE"));
        assert!(!german.matches_language("ja"));

        let japanese = LocalizedName::new("Name", Some("ja".to_owned()));
        assert!(japanese.matches_language("ja"));
        assert!(!japanese.matches_language("de"));
    }
}
