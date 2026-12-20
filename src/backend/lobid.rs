use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::Value;

use super::{dedup_links, external_link, fragment, is_wikipedia, non_empty, parse_wkt};
use crate::client::Backend;
use crate::date::{GndDate, Period};
use crate::error::Error;
use crate::id::GndId;
use crate::model::{
    ConferenceOrEvent, Coordinates, CorporateBody, Entity, ExternalLink, Family, Link,
    LocalizedName, NamePlaceholder, Person, Place, Record, RecordMeta, Relation, SubjectCategory,
    SubjectHeading, Work,
};
use crate::vocab::{DescriptionLevel, EntityType, Gender, PersonKind, RelationKind};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecordDto {
    pub id: String,
    #[serde(default)]
    pub gnd_identifier: Option<String>,
    #[serde(default)]
    pub preferred_name: Option<String>,
    #[serde(rename = "type", default)]
    pub types: Vec<String>,
    #[serde(default)]
    pub variant_name: Vec<String>,
    #[serde(default)]
    pub deprecated_uri: Vec<String>,
    #[serde(default)]
    pub same_as: Vec<LinkDto>,
    #[serde(default)]
    pub wikipedia: Vec<LinkDto>,
    #[serde(default)]
    pub homepage: Vec<LinkDto>,
    #[serde(default)]
    pub geographic_area_code: Vec<LinkDto>,
    #[serde(default)]
    pub gnd_subject_category: Vec<LinkDto>,
    #[serde(default)]
    pub biographical_or_historical_information: Vec<String>,
    #[serde(default)]
    pub described_by: Option<DescribedByDto>,
    #[serde(default)]
    pub created: Option<String>,

    #[serde(default)]
    pub preferred_name_entity_for_the_person: Option<NameEntityDto>,
    #[serde(default)]
    pub gender: Vec<LinkDto>,
    #[serde(default)]
    pub date_of_birth: Vec<String>,
    #[serde(default)]
    pub date_of_death: Vec<String>,
    #[serde(default)]
    pub place_of_birth: Vec<LinkDto>,
    #[serde(default)]
    pub place_of_death: Vec<LinkDto>,
    #[serde(default)]
    pub place_of_activity: Vec<LinkDto>,
    #[serde(default)]
    pub period_of_activity: Vec<String>,
    #[serde(default)]
    pub profession_or_occupation: Vec<LinkDto>,
    #[serde(default)]
    pub field_of_study: Vec<LinkDto>,
    #[serde(default)]
    pub affiliation: Vec<LinkDto>,
    #[serde(default)]
    pub academic_degree: Vec<String>,

    #[serde(default)]
    pub place_of_business: Vec<LinkDto>,
    #[serde(default)]
    pub date_of_establishment: Vec<String>,
    #[serde(default)]
    pub date_of_termination: Vec<String>,
    #[serde(default)]
    pub preceding_corporate_body: Vec<LinkDto>,
    #[serde(default)]
    pub succeeding_corporate_body: Vec<LinkDto>,
    #[serde(default)]
    pub abbreviated_name_for_the_corporate_body: Vec<String>,
    #[serde(default)]
    pub abbreviated_name_for_the_place_or_geographic_name: Vec<String>,

    #[serde(default)]
    pub place_of_conference_or_event: Vec<LinkDto>,
    #[serde(default)]
    pub date_of_conference_or_event: Vec<String>,
    #[serde(default)]
    pub organizer_or_host: Vec<LinkDto>,

    #[serde(default)]
    pub has_geometry: Vec<GeometryDto>,

    #[serde(default)]
    pub first_author: Vec<LinkDto>,
    #[serde(default)]
    pub form_of_work_and_expression: Vec<LinkDto>,
    #[serde(default)]
    pub language_code: Vec<LinkDto>,
    #[serde(default)]
    pub date_of_publication: Vec<String>,
    #[serde(default)]
    pub preceding_work: Vec<LinkDto>,
    #[serde(default)]
    pub related_work: Vec<LinkDto>,
    #[serde(default)]
    pub literary_source: Vec<LinkDto>,
    #[serde(default)]
    pub using_instructions: Vec<String>,

    #[serde(default)]
    pub related_term: Vec<LinkDto>,
    #[serde(default)]
    pub broader_term_general: Vec<LinkDto>,
    #[serde(default)]
    pub narrower_term_general: Vec<LinkDto>,
    #[serde(default)]
    pub close_match: Vec<LinkDto>,
    #[serde(default)]
    pub definition: Vec<String>,

    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct LinkDto {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NameEntityDto {
    #[serde(default)]
    forename: Vec<String>,
    #[serde(default)]
    surname: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DescribedByDto {
    #[serde(default)]
    date_created: Option<String>,
    #[serde(default)]
    date_modified: Option<String>,
    #[serde(default)]
    license: Option<LinkDto>,
    #[serde(default)]
    description_level: Option<LinkDto>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeometryDto {
    #[serde(default, rename = "asWKT")]
    as_wkt: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SearchDto {
    #[serde(default)]
    pub member: Vec<RecordDto>,
    #[serde(default)]
    pub total_items: usize,
}

pub(crate) fn parse_json(json: &str) -> Result<Record, Error> {
    let dto: RecordDto = serde_json::from_str(json)?;
    Record::try_from(dto)
}

impl TryFrom<RecordDto> for Record {
    type Error = Error;

    fn try_from(dto: RecordDto) -> Result<Self, Self::Error> {
        let id: GndId = dto
            .gnd_identifier
            .as_deref()
            .and_then(|value| value.parse().ok())
            .or_else(|| dto.id.parse().ok())
            .ok_or_else(|| Error::Parse(format!("record has no valid GND ID ({})", dto.id)))?;

        let preferred_name = dto
            .preferred_name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .ok_or_else(|| Error::Parse(format!("record {id} has no preferred name")))?;

        let types = EntityType::normalise(
            dto.types
                .iter()
                .filter_map(|value| EntityType::parse(value)),
        );
        let Some(category) = types.first().copied().map(EntityType::category) else {
            return Err(Error::Parse(format!(
                "record {id} has no known entity type"
            )));
        };

        let entity = build_entity(&dto, &types, category, &preferred_name);

        Ok(Self {
            id: id.clone(),
            deprecated_ids: dedup_ids(
                dto.deprecated_uri
                    .iter()
                    .filter_map(|uri| uri.parse::<GndId>().ok())
                    .filter(|deprecated| deprecated != &id),
            ),
            types,
            preferred_name,
            variant_names: dto
                .variant_name
                .iter()
                .map(|name| LocalizedName::new(name.clone(), None))
                .collect(),
            same_as: external_links(&dto.same_as),
            wikipedia: wikipedia_urls(&dto),
            homepage: dto
                .homepage
                .iter()
                .filter_map(|link| link.id.clone())
                .collect(),
            geographic_area_codes: dto
                .geographic_area_code
                .iter()
                .filter_map(|link| link.id.as_deref().and_then(fragment).map(str::to_owned))
                .collect(),
            subject_categories: subject_categories(&dto.gnd_subject_category),
            biographical_info: dto.biographical_or_historical_information.clone(),
            meta: record_meta(&dto),
            source: Backend::Lobid,
            entity,
        })
    }
}

fn build_entity(
    dto: &RecordDto,
    types: &[EntityType],
    category: crate::vocab::EntityCategory,
    preferred_name: &str,
) -> Entity {
    match category {
        crate::vocab::EntityCategory::Person => {
            if types.contains(&EntityType::UndifferentiatedPerson) {
                let (forename, surname) = person_names(dto, preferred_name);
                Entity::NamePlaceholder(NamePlaceholder {
                    name: preferred_name.to_owned(),
                    forename,
                    surname,
                })
            } else {
                let (forename, surname) = person_names(dto, preferred_name);
                Entity::Person(Person {
                    kind: types
                        .iter()
                        .find_map(|entity_type| PersonKind::from_entity_type(*entity_type))
                        .unwrap_or(PersonKind::Individual),
                    forename,
                    surname,
                    gender: dto.gender.iter().filter_map(gender).collect(),
                    date_of_birth: first_date(&dto.date_of_birth),
                    date_of_death: first_date(&dto.date_of_death),
                    place_of_birth: first_link(&dto.place_of_birth),
                    place_of_death: first_link(&dto.place_of_death),
                    places_of_activity: dedup_links(links(&dto.place_of_activity)),
                    period_of_activity: first_string(&dto.period_of_activity).map(Period::parse),
                    occupations: dedup_links(links(&dto.profession_or_occupation)),
                    fields_of_study: dedup_links(links(&dto.field_of_study)),
                    affiliations: dedup_links(links(&dto.affiliation)),
                    academic_degrees: dto.academic_degree.clone(),
                    relations: relations_from_extra(&dto.extra),
                })
            }
        }
        crate::vocab::EntityCategory::Family => Entity::Family(Family {
            places_of_activity: dedup_links(links(&dto.place_of_activity)),
            relations: relations_from_extra(&dto.extra),
        }),
        crate::vocab::EntityCategory::CorporateBody => Entity::CorporateBody(CorporateBody {
            place_of_business: dedup_links(links(&dto.place_of_business)),
            date_of_founding: first_date(&dto.date_of_establishment),
            date_of_termination: first_date(&dto.date_of_termination),
            predecessors: dedup_links(links(&dto.preceding_corporate_body)),
            successors: dedup_links(links(&dto.succeeding_corporate_body)),
            members: links_from_extra(&dto.extra, &["member"]),
            affiliations: dedup_links(links(&dto.affiliation)),
            abbreviated_name: first_string(&dto.abbreviated_name_for_the_corporate_body),
            relations: relations_from_extra(&dto.extra),
        }),
        crate::vocab::EntityCategory::ConferenceOrEvent => {
            Entity::ConferenceOrEvent(ConferenceOrEvent {
                places: dedup_links(links(&dto.place_of_conference_or_event)),
                periods: dto
                    .date_of_conference_or_event
                    .iter()
                    .cloned()
                    .map(Period::parse)
                    .collect(),
                organizers: dedup_links(links(&dto.organizer_or_host)),
                participants: links_from_extra(&dto.extra, &["participant"]),
                relations: relations_from_extra(&dto.extra),
            })
        }
        crate::vocab::EntityCategory::Place => Entity::Place(Place {
            coordinates: coordinates(dto),
            date_of_establishment: first_date(&dto.date_of_establishment),
            abbreviated_name: first_string(&dto.abbreviated_name_for_the_place_or_geographic_name),
            relations: relations_from_extra(&dto.extra),
        }),
        crate::vocab::EntityCategory::Work => Entity::Work(Work {
            first_authors: dedup_links(links(&dto.first_author)),
            forms: dedup_links(links(&dto.form_of_work_and_expression)),
            language_codes: dto
                .language_code
                .iter()
                .filter_map(|link| link.id.as_deref().and_then(fragment).map(str::to_owned))
                .collect(),
            date_of_publication: first_string(&dto.date_of_publication).map(Period::parse),
            preceding_works: dedup_links(links(&dto.preceding_work)),
            related_works: dedup_links(links(&dto.related_work)),
            literary_sources: dedup_links(links(&dto.literary_source)),
            using_instructions: dto.using_instructions.clone(),
            relations: relations_from_extra(&dto.extra),
        }),
        crate::vocab::EntityCategory::SubjectHeading => Entity::SubjectHeading(SubjectHeading {
            related_terms: dedup_links(links(&dto.related_term)),
            broader_terms: dedup_links(links(&dto.broader_term_general).into_iter().chain(
                links_from_extra(
                    &dto.extra,
                    &["broaderTermPartitive", "broaderTermInstantial"],
                ),
            )),
            narrower_terms: dedup_links(links(&dto.narrower_term_general).into_iter().chain(
                links_from_extra(
                    &dto.extra,
                    &["narrowerTermPartitive", "narrowerTermInstantial"],
                ),
            )),
            close_matches: external_links(&dto.close_match),
            definition: dto.definition.clone(),
            relations: relations_from_extra(&dto.extra),
        }),
    }
}

fn person_names(dto: &RecordDto, preferred_name: &str) -> (Option<String>, Option<String>) {
    if let Some(entity) = &dto.preferred_name_entity_for_the_person {
        let forename = entity.forename.first().cloned();
        let surname = entity.surname.first().cloned();
        if forename.is_some() || surname.is_some() {
            return (forename, surname);
        }
    }
    match preferred_name.split_once(',') {
        Some((surname, forename)) => (
            non_empty(forename.trim()).map(str::to_owned),
            non_empty(surname.trim()).map(str::to_owned),
        ),
        None => (None, None),
    }
}

fn link(value: &LinkDto) -> Option<Link> {
    let id = value.id.as_deref()?.parse().ok()?;
    Some(Link {
        id,
        label: value.label.clone().filter(|label| !label.trim().is_empty()),
    })
}

fn links(values: &[LinkDto]) -> Vec<Link> {
    values.iter().filter_map(link).collect()
}

fn first_link(values: &[LinkDto]) -> Option<Link> {
    values.iter().find_map(link)
}

fn first_string(values: &[String]) -> Option<String> {
    values
        .iter()
        .find(|value| !value.trim().is_empty())
        .cloned()
}

fn first_date(values: &[String]) -> Option<GndDate> {
    first_string(values).map(|value| GndDate::parse(&value))
}

fn gender(value: &LinkDto) -> Option<Gender> {
    value.id.as_deref().and_then(Gender::parse)
}

fn dedup_ids(values: impl IntoIterator<Item = GndId>) -> Vec<GndId> {
    let mut seen = HashSet::new();
    values
        .into_iter()
        .filter(|id| seen.insert(id.clone()))
        .collect()
}

fn subject_categories(values: &[LinkDto]) -> Vec<SubjectCategory> {
    let mut seen = HashSet::new();
    values
        .iter()
        .filter_map(|link| {
            let notation = link.id.as_deref().and_then(fragment)?.to_owned();
            seen.insert(notation.clone()).then_some(SubjectCategory {
                notation,
                label: link.label.clone(),
            })
        })
        .collect()
}

fn wikipedia_urls(dto: &RecordDto) -> Vec<String> {
    let mut urls = Vec::new();
    let mut add = |url: &str| {
        if is_wikipedia(url) && !urls.iter().any(|known| known == url) {
            urls.push(url.to_owned());
        }
    };
    for link in &dto.wikipedia {
        if let Some(id) = &link.id {
            add(id);
        }
    }
    for link in &dto.same_as {
        if let Some(id) = &link.id {
            add(id);
        }
    }
    urls
}

fn external_links(values: &[LinkDto]) -> Vec<ExternalLink> {
    let mut seen = HashSet::new();
    values
        .iter()
        .filter_map(|link| {
            let url = link.id.as_deref()?;
            if !seen.insert(url.to_owned()) {
                return None;
            }
            external_link(url)
        })
        .collect()
}

fn record_meta(dto: &RecordDto) -> RecordMeta {
    let described = dto.described_by.as_ref();
    RecordMeta {
        created: dto
            .created
            .clone()
            .or_else(|| described.and_then(|described| described.date_created.clone())),
        modified: described.and_then(|described| described.date_modified.clone()),
        description_level: described
            .and_then(|described| described.description_level.as_ref())
            .and_then(|link| link.id.as_deref())
            .and_then(fragment)
            .and_then(DescriptionLevel::parse),
        license: described
            .and_then(|described| described.license.as_ref())
            .and_then(|link| link.id.clone()),
    }
}

fn relations_from_extra(extra: &HashMap<String, Value>) -> Vec<Relation> {
    let mut relations = Vec::new();
    let mut seen = HashSet::new();
    for (key, value) in extra {
        let Some(kind) = RelationKind::parse(key) else {
            continue;
        };
        let Some(items) = value.as_array() else {
            continue;
        };
        for item in items {
            let Some(target) = link_from_json(item) else {
                continue;
            };
            if seen.insert((kind, target.id.clone())) {
                relations.push(Relation { kind, target });
            }
        }
    }
    relations.sort_by(|a, b| (a.kind, &a.target.id).cmp(&(b.kind, &b.target.id)));
    relations
}

fn link_from_json(value: &Value) -> Option<Link> {
    let id = value.get("id")?.as_str()?.parse().ok()?;
    let label = value
        .get("label")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .filter(|label| !label.trim().is_empty());
    Some(Link { id, label })
}

fn links_from_extra(extra: &HashMap<String, Value>, keys: &[&str]) -> Vec<Link> {
    let mut links = Vec::new();
    for key in keys {
        if let Some(Value::Array(items)) = extra.get(*key) {
            links.extend(items.iter().filter_map(link_from_json));
        }
    }
    dedup_links(links)
}

fn coordinates(dto: &RecordDto) -> Vec<Coordinates> {
    let mut coordinates = Vec::new();
    for geometry in &dto.has_geometry {
        for wkt in &geometry.as_wkt {
            if let Some(point) = parse_wkt(wkt)
                && !coordinates.contains(&point)
            {
                coordinates.push(point);
            }
        }
    }
    coordinates
}
