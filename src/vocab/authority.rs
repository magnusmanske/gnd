use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A recognised external authority file.
///
/// Unknown hosts map to `None` in [`crate::ExternalLink::authority`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Authority {
    Viaf,
    Wikidata,
    Isni,
    Orcid,
    Lcnaf,
    Bnf,
    Gnd,
    DbPedia,
    Geonames,
}

impl Authority {
    pub const ALL: &'static [Self] = &[
        Self::Viaf,
        Self::Wikidata,
        Self::Isni,
        Self::Orcid,
        Self::Lcnaf,
        Self::Bnf,
        Self::Gnd,
        Self::DbPedia,
        Self::Geonames,
    ];

    /// A representative base URL for this authority.
    pub const fn iri(self) -> &'static str {
        match self {
            Self::Viaf => "https://viaf.org",
            Self::Wikidata => "https://www.wikidata.org",
            Self::Isni => "https://isni.org",
            Self::Orcid => "https://orcid.org",
            Self::Lcnaf => "https://id.loc.gov",
            Self::Bnf => "https://data.bnf.fr",
            Self::Gnd => "https://d-nb.info/gnd",
            Self::DbPedia => "https://dbpedia.org",
            Self::Geonames => "https://www.geonames.org",
        }
    }

    /// A short human-readable name.
    pub const fn local_name(self) -> &'static str {
        match self {
            Self::Viaf => "VIAF",
            Self::Wikidata => "Wikidata",
            Self::Isni => "ISNI",
            Self::Orcid => "ORCID",
            Self::Lcnaf => "LCNAF",
            Self::Bnf => "BnF",
            Self::Gnd => "GND",
            Self::DbPedia => "DBpedia",
            Self::Geonames => "GeoNames",
        }
    }

    /// Recognises an authority from a URL's host and path.
    pub fn from_url(url: &str) -> Option<Self> {
        let url = url.to_ascii_lowercase();
        if url.contains("viaf.org") {
            Some(Self::Viaf)
        } else if url.contains("wikidata.org") {
            Some(Self::Wikidata)
        } else if url.contains("isni.org") {
            Some(Self::Isni)
        } else if url.contains("orcid.org") {
            Some(Self::Orcid)
        } else if url.contains("id.loc.gov") {
            Some(Self::Lcnaf)
        } else if url.contains("bnf.fr") {
            Some(Self::Bnf)
        } else if url.contains("d-nb.info/gnd") {
            Some(Self::Gnd)
        } else if url.contains("dbpedia.org") {
            Some(Self::DbPedia)
        } else if url.contains("geonames.org") {
            Some(Self::Geonames)
        } else {
            None
        }
    }

    /// Parses a human-readable name or IRI.
    pub fn parse(value: &str) -> Option<Self> {
        let local = value.trim();
        Self::ALL
            .iter()
            .copied()
            .find(|authority| authority.local_name().eq_ignore_ascii_case(local))
    }
}

impl fmt::Display for Authority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.local_name())
    }
}

impl FromStr for Authority {
    type Err = crate::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value).ok_or_else(|| crate::Error::Parse(format!("unknown Authority: {value}")))
    }
}

impl Serialize for Authority {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.local_name())
    }
}

impl<'de> Deserialize<'de> for Authority {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown Authority: {value}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_hosts() {
        assert_eq!(
            Authority::from_url("http://viaf.org/viaf/123"),
            Some(Authority::Viaf)
        );
        assert_eq!(
            Authority::from_url("http://www.wikidata.org/entity/Q1"),
            Some(Authority::Wikidata)
        );
        assert_eq!(Authority::from_url("https://example.org/x"), None);
    }
}
