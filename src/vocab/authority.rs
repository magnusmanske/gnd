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
    #[must_use]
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
    #[must_use]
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

    /// The substring a URL must contain to identify this authority.
    const fn host(self) -> &'static str {
        match self {
            Self::Viaf => "viaf.org",
            Self::Wikidata => "wikidata.org",
            Self::Isni => "isni.org",
            Self::Orcid => "orcid.org",
            Self::Lcnaf => "id.loc.gov",
            Self::Bnf => "bnf.fr",
            Self::Gnd => "d-nb.info/gnd",
            Self::DbPedia => "dbpedia.org",
            Self::Geonames => "geonames.org",
        }
    }

    /// Recognises an authority from a URL's host and path.
    #[must_use]
    pub fn from_url(url: &str) -> Option<Self> {
        let url = url.to_ascii_lowercase();
        Self::ALL
            .iter()
            .copied()
            .find(|authority| url.contains(authority.host()))
    }

    /// Parses a human-readable name (case-insensitive).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let local = value.trim();
        Self::ALL
            .iter()
            .copied()
            .find(|authority| authority.local_name().eq_ignore_ascii_case(local))
    }
}

named_enum_impls!(Authority);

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
