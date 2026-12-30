/// The part after `#` in an IRI, or the whole value when there is none.
pub(crate) fn local_fragment(value: &str) -> &str {
    value.rsplit_once('#').map_or(value, |(_, local)| local)
}

/// Implements `Display`, `FromStr` and serde for a vocabulary enum that
/// provides `local_name(self)` and `parse(&str)`.
macro_rules! named_enum_impls {
    ($name:ident) => {
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.local_name())
            }
        }

        impl std::str::FromStr for $name {
            type Err = crate::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::parse(value).ok_or_else(|| {
                    crate::Error::Parse(format!("unknown {}: {value}", stringify!($name)))
                })
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.local_name())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = <String as serde::Deserialize>::deserialize(deserializer)?;
                Self::parse(&value).ok_or_else(|| {
                    serde::de::Error::custom(format!("unknown {}: {value}", stringify!($name)))
                })
            }
        }
    };
}

/// Declares a vocabulary enum with a canonical IRI per variant.
///
/// Generates `ALL`, `iri`, `local_name`, `parse`, `Display`, `FromStr` and
/// serde implementations. Parsing accepts either the full IRI or its
/// fragment (the part after `#`).
macro_rules! iri_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $iri:literal
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[non_exhaustive]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )*
        }

        impl $name {
            /// All variants, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// The canonical IRI for this value.
            #[must_use]
            pub const fn iri(self) -> &'static str {
                match self {
                    $(Self::$variant => $iri,)*
                }
            }

            /// The part of the IRI after `#`.
            #[must_use]
            pub fn local_name(self) -> &'static str {
                $crate::vocab::local_fragment(self.iri())
            }

            /// Parses an IRI or a fragment. Returns `None` for unknown values.
            #[must_use]
            pub fn parse(value: &str) -> Option<Self> {
                let local = $crate::vocab::local_fragment(value.trim());
                Self::ALL
                    .iter()
                    .copied()
                    .find(|item| item.local_name() == local)
            }
        }

        named_enum_impls!($name);
    };
}

mod authority;
mod description;
mod entity_type;
mod gender;
mod person;
mod relation;

pub use authority::Authority;
pub use description::DescriptionLevel;
pub use entity_type::{EntityCategory, EntityType};
pub use gender::Gender;
pub use person::PersonKind;
pub use relation::RelationKind;

#[cfg(test)]
mod tests {
    use std::fmt::{Debug, Display};
    use std::str::FromStr;

    use serde::Serialize;
    use serde::de::DeserializeOwned;

    use super::*;

    fn assert_round_trip<T>(value: T)
    where
        T: Copy + Debug + PartialEq + Display + FromStr + Serialize + DeserializeOwned,
        T::Err: Debug,
    {
        assert_eq!(value.to_string().parse::<T>().unwrap(), value);
        let json = serde_json::to_string(&value).unwrap();
        assert_eq!(serde_json::from_str::<T>(&json).unwrap(), value);
    }

    fn assert_rejects_unknown<T>()
    where
        T: FromStr + DeserializeOwned,
    {
        assert!("definitely-not-a-gnd-term".parse::<T>().is_err());
        assert!(serde_json::from_str::<T>("\"definitely-not-a-gnd-term\"").is_err());
    }

    #[test]
    fn extracts_local_fragments() {
        assert_eq!(local_fragment("https://example.org/vocab#Term"), "Term");
        assert_eq!(local_fragment("Term"), "Term");
    }

    #[test]
    fn entity_types_round_trip_and_parse_identifiers() {
        for &entity_type in EntityType::ALL {
            assert_round_trip(entity_type);
            assert_eq!(EntityType::parse(entity_type.iri()), Some(entity_type));
            assert_eq!(
                EntityType::parse(entity_type.local_name()),
                Some(entity_type)
            );
            let category = entity_type.category();
            assert_eq!(
                EntityCategory::parse(category.iri()),
                Some(category),
                "category IRI mismatch for {entity_type:?}"
            );
            assert_eq!(
                EntityCategory::parse(category.local_name()),
                Some(category),
                "category name mismatch for {entity_type:?}"
            );
            for &supertype in entity_type.supertypes() {
                assert_eq!(supertype.category(), category);
            }
            assert!(entity_type.specificity() >= 10);
        }
        assert_eq!(
            EntityType::parse("  https://example.org/vocab#Work  "),
            Some(EntityType::Work)
        );
        assert_eq!(EntityType::parse("AuthorityResource"), None);
        assert_rejects_unknown::<EntityType>();
    }

    #[test]
    fn entity_categories_round_trip() {
        for &category in EntityCategory::ALL {
            assert_round_trip(category);
            assert_eq!(EntityCategory::parse(category.iri()), Some(category));
            assert_eq!(EntityCategory::parse(category.local_name()), Some(category));
        }
        assert_eq!(
            EntityCategory::parse("PlaceOrGeographicName"),
            Some(EntityCategory::Place)
        );
        assert_eq!(EntityCategory::parse("Unknown"), None);
        assert_rejects_unknown::<EntityCategory>();
    }

    #[test]
    fn authority_terms_round_trip_and_match_urls() {
        for &authority in Authority::ALL {
            assert_round_trip(authority);
            assert_eq!(Authority::from_url(authority.iri()), Some(authority));
            assert_eq!(Authority::parse(authority.local_name()), Some(authority));
            assert_eq!(
                Authority::parse(&authority.local_name().to_ascii_uppercase()),
                Some(authority)
            );
            assert_eq!(
                Authority::parse(&format!("  {}  ", authority.local_name())),
                Some(authority)
            );
        }
        assert_eq!(Authority::from_url("https://example.org/thing"), None);
        assert_eq!(Authority::parse("unknown"), None);
        assert_rejects_unknown::<Authority>();
    }

    #[test]
    fn description_levels_round_trip_and_number() {
        for (index, &level) in DescriptionLevel::ALL.iter().enumerate() {
            assert_round_trip(level);
            assert_eq!(DescriptionLevel::parse(level.iri()), Some(level));
            assert_eq!(usize::from(level.number()), index + 1);
        }
        assert_rejects_unknown::<DescriptionLevel>();
    }

    #[test]
    fn person_kinds_round_trip_and_map_to_entity_types() {
        for &kind in PersonKind::ALL {
            assert_round_trip(kind);
            assert_eq!(PersonKind::parse(kind.local_name()), Some(kind));
            assert_eq!(PersonKind::parse(kind.iri()), Some(kind));
            let entity_type = EntityType::parse(kind.iri()).unwrap();
            assert_eq!(PersonKind::from_entity_type(entity_type), Some(kind));
        }
        assert_eq!(
            PersonKind::from_entity_type(EntityType::Person),
            Some(PersonKind::Individual)
        );
        assert_eq!(PersonKind::from_entity_type(EntityType::Work), None);
        assert_eq!(PersonKind::parse("Person"), Some(PersonKind::Individual));
        assert_eq!(
            PersonKind::parse("RoyalOrMemberOfARoyalHouse"),
            Some(PersonKind::Royal)
        );
        assert_eq!(PersonKind::parse("unknown"), None);
        assert_eq!(PersonKind::from_entity_types(&[]), PersonKind::Individual);
        assert_eq!(
            PersonKind::from_entity_types(&[EntityType::Work, EntityType::Pseudonym]),
            PersonKind::Pseudonym
        );
        assert_rejects_unknown::<PersonKind>();
    }

    #[test]
    fn gender_and_relation_terms_round_trip() {
        for &gender in Gender::ALL {
            assert_round_trip(gender);
            assert_eq!(Gender::parse(gender.iri()), Some(gender));
        }
        for &relation in RelationKind::ALL {
            assert_round_trip(relation);
            assert_eq!(RelationKind::parse(relation.local_name()), Some(relation));
            assert_eq!(RelationKind::parse(relation.iri()), Some(relation));
        }
        assert_rejects_unknown::<Gender>();
        assert_rejects_unknown::<RelationKind>();
    }
}
