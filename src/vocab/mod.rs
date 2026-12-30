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
