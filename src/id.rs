use std::borrow::Borrow;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Error;

/// A validated GND ID.
///
/// Accepts bare IDs (`132539691`, `4031483-2`, `11854358X`), `gnd/…` paths and
/// full `d-nb.info` URIs. The inner string is restricted to ASCII
/// alphanumerics and hyphens, so it is always safe to embed in a URL path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct GndId(String);

impl GndId {
    /// Parses and validates a GND ID.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidId`] if the value is not a valid ID or GND URI.
    pub fn new(value: impl AsRef<str>) -> Result<Self, Error> {
        value.as_ref().parse()
    }

    /// The bare ID, without URI prefix.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The canonical `d-nb.info` URI.
    #[must_use]
    pub fn uri(&self) -> String {
        format!("https://d-nb.info/gnd/{}", self.0)
    }
}

impl FromStr for GndId {
    type Err = Error;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let mut value = input.trim();
        let mut from_uri = false;

        if let Some((_, id)) = value.rsplit_once("/gnd/") {
            value = id;
            from_uri = true;
        } else if let Some(id) = value.strip_prefix("gnd/") {
            value = id;
            from_uri = true;
        }

        // Query strings and fragments are never part of an ID.
        if let Some((id, _)) = value.split_once(['?', '#']) {
            value = id;
        }
        value = value.trim_end_matches('/');

        if from_uri {
            // Resource URLs may append `/about`, `/about/lds.ttl` or `.json`.
            if let Some((id, _)) = value.split_once('/') {
                value = id;
            }
            if let Some(id) = value.strip_suffix(".json") {
                value = id;
            }
        }

        if is_valid(value) {
            Ok(Self(value.to_owned()))
        } else {
            Err(Error::InvalidId(input.to_owned()))
        }
    }
}

impl fmt::Display for GndId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for GndId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for GndId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for GndId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

fn is_valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && value.starts_with(|c: char| c.is_ascii_alphanumeric())
        && value.ends_with(|c: char| c.is_ascii_alphanumeric())
}

/// The outcome of resolving an ID without fetching its record.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdStatus {
    /// The ID is current.
    Current,
    /// The ID was merged into another record.
    Merged { into: GndId },
    /// The ID does not exist (or lobid reported its generic 500 for it).
    NotFound,
}

impl IdStatus {
    /// Returns the target ID if this ID was merged.
    #[must_use]
    pub fn merged_into(&self) -> Option<&GndId> {
        match self {
            Self::Merged { into } => Some(into),
            _ => None,
        }
    }

    /// Returns whether the ID is current.
    #[must_use]
    pub fn is_current(&self) -> bool {
        matches!(self, Self::Current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain_ids() {
        assert_eq!("132539691".parse::<GndId>().unwrap().as_str(), "132539691");
        assert_eq!("4031483-2".parse::<GndId>().unwrap().as_str(), "4031483-2");
        assert_eq!("11854358X".parse::<GndId>().unwrap().as_str(), "11854358X");
    }

    #[test]
    fn accepts_uris_and_prefixes() {
        for input in [
            "https://d-nb.info/gnd/132539691",
            "http://d-nb.info/gnd/132539691/",
            "d-nb.info/gnd/132539691",
            "gnd/132539691",
            "https://d-nb.info/gnd/132539691/about",
            "https://lobid.org/gnd/132539691",
        ] {
            assert_eq!(input.parse::<GndId>().unwrap().as_str(), "132539691");
        }
    }

    #[test]
    fn rejects_invalid_ids() {
        for input in ["", " ", "12/34", "../x", "-123", "123-"] {
            assert!(input.parse::<GndId>().is_err(), "accepted {input:?}");
        }
    }

    #[test]
    fn strips_query_and_fragment() {
        assert_eq!(
            "https://lobid.org/gnd/132539691?format=json"
                .parse::<GndId>()
                .unwrap()
                .as_str(),
            "132539691"
        );
        assert_eq!(
            "https://d-nb.info/gnd/132539691#about"
                .parse::<GndId>()
                .unwrap()
                .as_str(),
            "132539691"
        );
    }

    #[test]
    fn builds_uri() {
        let id: GndId = "4031483-2".parse().unwrap();
        assert_eq!(id.uri(), "https://d-nb.info/gnd/4031483-2");
        assert_eq!(id.to_string(), "4031483-2");
    }

    #[test]
    fn constructs_and_borrows_ids() {
        let id = GndId::new("  132539691  ").unwrap();
        assert_eq!(id.as_ref(), "132539691");

        let ids = std::collections::HashMap::from([(id.clone(), 1)]);
        assert_eq!(ids.get("132539691"), Some(&1));
        assert!(matches!(GndId::new("not an id"), Err(Error::InvalidId(_))));
    }

    #[test]
    fn enforces_id_boundaries() {
        assert!(GndId::new("a".repeat(32)).is_ok());
        assert!(GndId::new("a".repeat(33)).is_err());
        assert!(GndId::new("1-2").is_ok());
    }

    #[test]
    fn serializes_and_deserializes_ids() {
        let id: GndId = serde_json::from_str("\"132539691\"").unwrap();
        assert_eq!(id.as_str(), "132539691");
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"132539691\"");
        assert!(serde_json::from_str::<GndId>("\"not an id\"").is_err());
    }

    #[test]
    fn reports_id_status() {
        let merged = IdStatus::Merged {
            into: "1186749938".parse().unwrap(),
        };
        assert_eq!(merged.merged_into().unwrap().as_str(), "1186749938");
        assert!(!merged.is_current());

        assert!(IdStatus::Current.is_current());
        assert_eq!(IdStatus::Current.merged_into(), None);
        assert!(!IdStatus::NotFound.is_current());
        assert_eq!(IdStatus::NotFound.merged_into(), None);
    }
}
