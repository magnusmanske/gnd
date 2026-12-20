use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::vocab::EntityType;

/// The kind of an individualised person.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PersonKind {
    Individual,
    Pseudonym,
    CollectivePseudonym,
    Royal,
    LiteraryCharacter,
    Deity,
    Spirit,
}

impl PersonKind {
    pub const ALL: &'static [Self] = &[
        Self::Individual,
        Self::Pseudonym,
        Self::CollectivePseudonym,
        Self::Royal,
        Self::LiteraryCharacter,
        Self::Deity,
        Self::Spirit,
    ];

    /// The most specific GND class corresponding to this kind.
    pub const fn iri(self) -> &'static str {
        match self {
            Self::Individual => EntityType::DifferentiatedPerson.iri(),
            Self::Pseudonym => EntityType::Pseudonym.iri(),
            Self::CollectivePseudonym => EntityType::CollectivePseudonym.iri(),
            Self::Royal => EntityType::RoyalOrMemberOfARoyalHouse.iri(),
            Self::LiteraryCharacter => EntityType::LiteraryOrLegendaryCharacter.iri(),
            Self::Deity => EntityType::Gods.iri(),
            Self::Spirit => EntityType::Spirits.iri(),
        }
    }

    /// A human-readable name.
    pub const fn local_name(self) -> &'static str {
        match self {
            Self::Individual => "Individual",
            Self::Pseudonym => "Pseudonym",
            Self::CollectivePseudonym => "CollectivePseudonym",
            Self::Royal => "Royal",
            Self::LiteraryCharacter => "LiteraryCharacter",
            Self::Deity => "Deity",
            Self::Spirit => "Spirit",
        }
    }

    /// Derives the kind from the most specific entity type.
    pub(crate) const fn from_entity_type(entity_type: EntityType) -> Option<Self> {
        match entity_type {
            EntityType::DifferentiatedPerson | EntityType::Person => Some(Self::Individual),
            EntityType::Pseudonym => Some(Self::Pseudonym),
            EntityType::CollectivePseudonym => Some(Self::CollectivePseudonym),
            EntityType::RoyalOrMemberOfARoyalHouse => Some(Self::Royal),
            EntityType::LiteraryOrLegendaryCharacter => Some(Self::LiteraryCharacter),
            EntityType::Gods => Some(Self::Deity),
            EntityType::Spirits => Some(Self::Spirit),
            _ => None,
        }
    }

    /// Parses a human-readable name, GND class name or IRI.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let local = value.rsplit_once('#').map_or(value, |(_, local)| local);
        match local {
            "Individual" | "DifferentiatedPerson" | "Person" => Some(Self::Individual),
            "Pseudonym" => Some(Self::Pseudonym),
            "CollectivePseudonym" => Some(Self::CollectivePseudonym),
            "Royal" | "RoyalOrMemberOfARoyalHouse" => Some(Self::Royal),
            "LiteraryCharacter" | "LiteraryOrLegendaryCharacter" => Some(Self::LiteraryCharacter),
            "Deity" | "Gods" => Some(Self::Deity),
            "Spirit" | "Spirits" => Some(Self::Spirit),
            _ => None,
        }
    }
}

impl fmt::Display for PersonKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.local_name())
    }
}

impl FromStr for PersonKind {
    type Err = crate::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
            .ok_or_else(|| crate::Error::Parse(format!("unknown PersonKind: {value}")))
    }
}

impl Serialize for PersonKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.local_name())
    }
}

impl<'de> Deserialize<'de> for PersonKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown PersonKind: {value}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_kind() {
        assert_eq!(
            PersonKind::from_entity_type(EntityType::CollectivePseudonym),
            Some(PersonKind::CollectivePseudonym)
        );
        assert_eq!(
            PersonKind::from_entity_type(EntityType::DifferentiatedPerson),
            Some(PersonKind::Individual)
        );
        assert_eq!(PersonKind::from_entity_type(EntityType::Work), None);
    }
}
