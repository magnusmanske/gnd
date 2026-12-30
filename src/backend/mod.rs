use std::collections::HashSet;
use std::hash::Hash;

use crate::error::Error;
use crate::id::GndId;
use crate::model::{Coordinates, ExternalLink, Link, Relation};
use crate::vocab::{Authority, EntityCategory, EntityType};

pub(crate) mod lobid;

#[cfg(feature = "dnb")]
pub(crate) mod dnb;

/// The fragment of an IRI, or its last path segment if it has no fragment.
pub(crate) fn fragment(iri: &str) -> Option<&str> {
    if let Some((_, fragment)) = iri.rsplit_once('#') {
        return non_empty(fragment);
    }
    iri.rsplit_once('/').and_then(|(_, tail)| non_empty(tail))
}

pub(crate) fn non_empty(value: &str) -> Option<&str> {
    (!value.is_empty()).then_some(value)
}

/// Extracts the fragment from each IRI, dropping those without one.
pub(crate) fn fragments<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    values
        .into_iter()
        .filter_map(fragment)
        .map(str::to_owned)
        .collect()
}

/// Removes duplicate strings, preserving first-seen order.
pub(crate) fn dedup_strings<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(*value))
        .map(str::to_owned)
        .collect()
}

pub(crate) fn is_wikipedia(url: &str) -> bool {
    url.to_ascii_lowercase().contains("wikipedia.org")
}

/// Builds an external link, skipping GND self-links and Wikipedia pages
/// (the latter are exposed separately in `Record::wikipedia`).
pub(crate) fn external_link(url: &str) -> Option<ExternalLink> {
    let authority = Authority::from_url(url);
    if is_wikipedia(url) || authority == Some(Authority::Gnd) {
        return None;
    }
    Some(ExternalLink {
        authority,
        url: url.to_owned(),
    })
}

/// Returns the coarse category of the most specific known entity type.
pub(crate) fn primary_category(types: &[EntityType], id: &GndId) -> Result<EntityCategory, Error> {
    types
        .first()
        .copied()
        .map(EntityType::category)
        .ok_or_else(|| Error::Parse(format!("record {id} has no known entity type")))
}

/// Builds deduplicated external links, preserving first-seen order.
pub(crate) fn dedup_external_links<'a>(
    urls: impl IntoIterator<Item = &'a str>,
) -> Vec<ExternalLink> {
    let mut seen = HashSet::new();
    urls.into_iter()
        .filter(|url| seen.insert(*url))
        .filter_map(external_link)
        .collect()
}

fn dedup_by_key<T, K: Eq + Hash>(
    values: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
) -> Vec<T> {
    let mut seen = HashSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(key(value)))
        .collect()
}

pub(crate) fn dedup_links(values: impl IntoIterator<Item = Link>) -> Vec<Link> {
    dedup_by_key(values, |link| link.id.clone())
}

pub(crate) fn dedup_ids(values: impl IntoIterator<Item = GndId>) -> Vec<GndId> {
    dedup_by_key(values, |id| id.clone())
}

/// Removes duplicate relations and sorts them by kind and target ID.
pub(crate) fn normalise_relations(relations: impl IntoIterator<Item = Relation>) -> Vec<Relation> {
    let mut relations = dedup_by_key(relations, |relation| {
        (relation.kind, relation.target.id.clone())
    });
    relations.sort_by(|a, b| (a.kind, &a.target.id).cmp(&(b.kind, &b.target.id)));
    relations
}

/// Parses and deduplicates deprecated IDs, dropping the current ID itself.
pub(crate) fn parse_deprecated_ids(uris: &[String], current: &GndId) -> Vec<GndId> {
    dedup_ids(
        uris.iter()
            .filter_map(|uri| uri.parse::<GndId>().ok())
            .filter(|deprecated| deprecated != current),
    )
}

/// Splits a preferred name such as `"Manske, Magnus"` into forename and
/// surname when the source does not provide structured name parts.
pub(crate) fn split_preferred_name(preferred_name: &str) -> (Option<String>, Option<String>) {
    match preferred_name.split_once(',') {
        Some((surname, forename)) => (
            non_empty(forename.trim()).map(str::to_owned),
            non_empty(surname.trim()).map(str::to_owned),
        ),
        None => (None, None),
    }
}

pub(crate) fn parse_wkt(value: &str) -> Option<Coordinates> {
    let inner = value
        .trim()
        .strip_prefix("Point")?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?
        .trim();
    let mut parts = inner.split_whitespace();
    let longitude: f64 = parts.next()?.parse().ok()?;
    let latitude: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some()
        || !(-180.0..=180.0).contains(&longitude)
        || !(-90.0..=90.0).contains(&latitude)
    {
        return None;
    }
    Some(Coordinates {
        latitude,
        longitude,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wkt_point() {
        let point = parse_wkt("Point ( +006.950000 +050.933333 )").unwrap();
        assert!((point.longitude - 6.95).abs() < f64::EPSILON);
        assert!((point.latitude - 50.933_333).abs() < 1e-5);
    }

    #[test]
    fn rejects_invalid_wkt() {
        assert!(parse_wkt("Point ( 200 100 )").is_none());
        assert!(parse_wkt("LineString (0 0, 1 1)").is_none());
        assert!(parse_wkt("Point (NaN 0)").is_none());
    }

    #[test]
    fn splits_preferred_name() {
        assert_eq!(
            split_preferred_name("Manske, Magnus"),
            (Some("Magnus".to_owned()), Some("Manske".to_owned()))
        );
        assert_eq!(
            split_preferred_name("Manske, "),
            (None, Some("Manske".to_owned()))
        );
        assert_eq!(split_preferred_name("Manske"), (None, None));
    }

    #[test]
    fn deduplicates_ids_preserving_order() {
        let ids: Vec<GndId> = ["1", "2", "1"]
            .into_iter()
            .map(|value| value.parse().unwrap())
            .collect();
        let deduped = dedup_ids(ids);
        let values: Vec<&str> = deduped.iter().map(GndId::as_str).collect();
        assert_eq!(values, ["1", "2"]);
    }
}
