use std::collections::HashSet;

use oxrdf::{NamedOrBlankNode, Term};
use oxttl::TurtleParser;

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

#[derive(Debug, Clone)]
enum Object {
    Iri(String),
    Literal {
        value: String,
        language: Option<String>,
    },
    Blank(String),
}

#[derive(Debug, Clone)]
struct Triple {
    subject: String,
    predicate: String,
    object: Object,
}

struct Graph {
    triples: Vec<Triple>,
}

impl Graph {
    fn parse(turtle: &str) -> Result<Self, Error> {
        let mut triples = Vec::new();
        for triple in TurtleParser::new().for_slice(turtle) {
            let triple = triple.map_err(|error| Error::Rdf(error.to_string()))?;
            let Some(object) = object_value(triple.object) else {
                continue;
            };
            triples.push(Triple {
                subject: subject_key(&triple.subject),
                predicate: triple.predicate.as_str().to_owned(),
                object,
            });
        }
        Ok(Self { triples })
    }

    fn objects<'a>(
        &'a self,
        subject: &'a str,
        predicate: &'a str,
    ) -> impl Iterator<Item = &'a Object> + 'a {
        self.triples
            .iter()
            .filter(move |triple| {
                triple.subject == subject && local(&triple.predicate) == predicate
            })
            .map(|triple| &triple.object)
    }

    fn literals(&self, subject: &str, predicate: &str) -> Vec<String> {
        self.objects(subject, predicate)
            .filter_map(|object| match object {
                Object::Literal { value, .. } => Some(value.clone()),
                _ => None,
            })
            .collect()
    }

    fn first_literal<'a>(&'a self, subject: &'a str, predicate: &'a str) -> Option<&'a str> {
        self.objects(subject, predicate)
            .find_map(|object| match object {
                Object::Literal { value, .. } => Some(value.as_str()),
                _ => None,
            })
    }

    fn first_iri<'a>(&'a self, subject: &'a str, predicate: &'a str) -> Option<&'a str> {
        self.objects(subject, predicate)
            .find_map(|object| match object {
                Object::Iri(value) => Some(value.as_str()),
                _ => None,
            })
    }

    fn iris<'a>(
        &'a self,
        subject: &'a str,
        predicate: &'a str,
    ) -> impl Iterator<Item = &'a str> + 'a {
        self.objects(subject, predicate)
            .filter_map(|object| match object {
                Object::Iri(value) => Some(value.as_str()),
                _ => None,
            })
    }

    fn links(&self, subject: &str, predicate: &str) -> Vec<Link> {
        self.objects(subject, predicate)
            .flat_map(|object| self.link_object(object))
            .collect()
    }

    fn link_object(&self, object: &Object) -> Vec<Link> {
        match object {
            Object::Iri(iri) => link_from_iri(iri).into_iter().collect(),
            Object::Blank(key) => {
                let mut items: Vec<(u32, &Object)> = self
                    .triples
                    .iter()
                    .filter(|triple| triple.subject.as_str() == key.as_str())
                    .filter_map(|triple| {
                        let index = local(&triple.predicate).strip_prefix('_')?.parse().ok()?;
                        Some((index, &triple.object))
                    })
                    .collect();
                items.sort_by_key(|(index, _)| *index);
                items
                    .into_iter()
                    .flat_map(|(_, object)| self.link_object(object))
                    .collect()
            }
            Object::Literal { .. } => Vec::new(),
        }
    }

    fn record_subject(&self) -> Option<(&str, &str)> {
        self.triples.iter().find_map(|triple| {
            if local(&triple.predicate) != "gndIdentifier" {
                return None;
            }
            match &triple.object {
                Object::Literal { value: id, .. } if !id.trim().is_empty() => {
                    Some((triple.subject.as_str(), id.as_str()))
                }
                _ => None,
            }
        })
    }

    fn types(&self, subject: &str) -> Vec<EntityType> {
        let mut values = Vec::new();
        for object in self.objects(subject, "type") {
            if let Object::Iri(iri) = object
                && let Some(entity_type) = EntityType::parse(iri)
            {
                values.push(entity_type);
                values.extend(entity_type.supertypes().iter().copied());
            }
        }
        EntityType::normalise(values)
    }

    fn preferred_name(&self, subject: &str) -> Option<String> {
        self.triples
            .iter()
            .filter(|triple| triple.subject == subject)
            .filter(|triple| is_name_predicate(local(&triple.predicate), "preferredName"))
            .find_map(|triple| match &triple.object {
                Object::Literal { value, .. } if !value.trim().is_empty() => Some(value.clone()),
                _ => None,
            })
    }

    fn variant_names(&self, subject: &str) -> Vec<LocalizedName> {
        self.triples
            .iter()
            .filter(|triple| triple.subject == subject)
            .filter(|triple| is_name_predicate(local(&triple.predicate), "variantName"))
            .filter_map(|triple| match &triple.object {
                Object::Literal { value, language } if !value.trim().is_empty() => {
                    Some(LocalizedName::new(value.clone(), language.clone()))
                }
                _ => None,
            })
            .collect()
    }

    fn person_names(
        &self,
        subject: &str,
        preferred_name: &str,
    ) -> (Option<String>, Option<String>) {
        let entity = self
            .triples
            .iter()
            .filter(|triple| triple.subject == subject)
            .find_map(|triple| match (&triple.object, local(&triple.predicate)) {
                (Object::Blank(key), predicate)
                    if predicate.starts_with("preferredNameEntityFor") =>
                {
                    Some(key.as_str())
                }
                _ => None,
            });

        if let Some(entity) = entity {
            let forename = self.first_literal(entity, "forename");
            let surname = self.first_literal(entity, "surname");
            if forename.is_some() || surname.is_some() {
                return (forename.map(str::to_owned), surname.map(str::to_owned));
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

    fn relations(&self, subject: &str) -> Vec<Relation> {
        let mut relations = Vec::new();
        let mut seen = HashSet::new();
        for triple in &self.triples {
            if triple.subject != subject {
                continue;
            }
            let Some(kind) = RelationKind::parse(local(&triple.predicate)) else {
                continue;
            };
            for target in self.link_object(&triple.object) {
                if seen.insert((kind, target.id.clone())) {
                    relations.push(Relation { kind, target });
                }
            }
        }
        relations.sort_by(|a, b| (a.kind, &a.target.id).cmp(&(b.kind, &b.target.id)));
        relations
    }

    fn coordinates(&self, subject: &str) -> Vec<Coordinates> {
        let mut coordinates = Vec::new();
        for object in self.objects(subject, "hasGeometry") {
            let wkt = match object {
                Object::Iri(iri) | Object::Blank(iri) => self.first_literal(iri, "asWKT"),
                Object::Literal { value, .. } => Some(value.as_str()),
            };
            if let Some(point) = wkt.and_then(parse_wkt)
                && !coordinates.contains(&point)
            {
                coordinates.push(point);
            }
        }
        coordinates
    }

    fn build_entity(
        &self,
        subject: &str,
        types: &[EntityType],
        category: crate::vocab::EntityCategory,
        preferred_name: &str,
    ) -> Entity {
        match category {
            crate::vocab::EntityCategory::Person => {
                let (forename, surname) = self.person_names(subject, preferred_name);
                if types.contains(&EntityType::UndifferentiatedPerson) {
                    Entity::NamePlaceholder(NamePlaceholder {
                        name: preferred_name.to_owned(),
                        forename,
                        surname,
                    })
                } else {
                    Entity::Person(Person {
                        kind: types
                            .iter()
                            .find_map(|entity_type| PersonKind::from_entity_type(*entity_type))
                            .unwrap_or(PersonKind::Individual),
                        forename,
                        surname,
                        gender: self
                            .iris(subject, "gender")
                            .filter_map(Gender::parse)
                            .collect(),
                        date_of_birth: self
                            .first_literal(subject, "dateOfBirth")
                            .map(GndDate::parse),
                        date_of_death: self
                            .first_literal(subject, "dateOfDeath")
                            .map(GndDate::parse),
                        place_of_birth: self.links(subject, "placeOfBirth").into_iter().next(),
                        place_of_death: self.links(subject, "placeOfDeath").into_iter().next(),
                        places_of_activity: dedup_links(self.links(subject, "placeOfActivity")),
                        period_of_activity: self
                            .first_literal(subject, "periodOfActivity")
                            .map(Period::parse),
                        occupations: dedup_links(self.links(subject, "professionOrOccupation")),
                        fields_of_study: dedup_links(self.links(subject, "fieldOfStudy")),
                        affiliations: dedup_links(self.links(subject, "affiliation")),
                        academic_degrees: self.literals(subject, "academicDegree"),
                        relations: self.relations(subject),
                    })
                }
            }
            crate::vocab::EntityCategory::Family => Entity::Family(Family {
                places_of_activity: dedup_links(self.links(subject, "placeOfActivity")),
                relations: self.relations(subject),
            }),
            crate::vocab::EntityCategory::CorporateBody => Entity::CorporateBody(CorporateBody {
                place_of_business: dedup_links(self.links(subject, "placeOfBusiness")),
                date_of_founding: self
                    .first_literal(subject, "dateOfEstablishment")
                    .map(GndDate::parse),
                date_of_termination: self
                    .first_literal(subject, "dateOfTermination")
                    .map(GndDate::parse),
                predecessors: dedup_links(self.links(subject, "precedingCorporateBody")),
                successors: dedup_links(self.links(subject, "succeedingCorporateBody")),
                members: dedup_links(self.links(subject, "member")),
                affiliations: dedup_links(self.links(subject, "affiliation")),
                abbreviated_name: self
                    .first_literal(subject, "abbreviatedNameForTheCorporateBody")
                    .map(str::to_owned),
                relations: self.relations(subject),
            }),
            crate::vocab::EntityCategory::ConferenceOrEvent => {
                Entity::ConferenceOrEvent(ConferenceOrEvent {
                    places: dedup_links(self.links(subject, "placeOfConferenceOrEvent")),
                    periods: self
                        .literals(subject, "dateOfConferenceOrEvent")
                        .into_iter()
                        .map(Period::parse)
                        .collect(),
                    organizers: dedup_links(self.links(subject, "organizerOrHost")),
                    participants: dedup_links(self.links(subject, "participant")),
                    relations: self.relations(subject),
                })
            }
            crate::vocab::EntityCategory::Place => Entity::Place(Place {
                coordinates: self.coordinates(subject),
                date_of_establishment: self
                    .first_literal(subject, "dateOfEstablishment")
                    .map(GndDate::parse),
                abbreviated_name: self
                    .first_literal(subject, "abbreviatedNameForThePlaceOrGeographicName")
                    .map(str::to_owned),
                relations: self.relations(subject),
            }),
            crate::vocab::EntityCategory::Work => Entity::Work(Work {
                first_authors: dedup_links(self.links(subject, "firstAuthor")),
                forms: dedup_links(self.links(subject, "formOfWorkAndExpression")),
                language_codes: self
                    .iris(subject, "languageCode")
                    .filter_map(fragment)
                    .map(str::to_owned)
                    .collect(),
                date_of_publication: self
                    .first_literal(subject, "dateOfPublication")
                    .map(Period::parse),
                preceding_works: dedup_links(self.links(subject, "precedingWork")),
                related_works: dedup_links(self.links(subject, "relatedWork")),
                literary_sources: dedup_links(self.links(subject, "literarySource")),
                using_instructions: self.literals(subject, "usingInstructions"),
                relations: self.relations(subject),
            }),
            crate::vocab::EntityCategory::SubjectHeading => {
                Entity::SubjectHeading(SubjectHeading {
                    related_terms: dedup_links(self.links(subject, "relatedTerm")),
                    broader_terms: dedup_links(
                        self.links(subject, "broaderTermGeneral")
                            .into_iter()
                            .chain(self.links(subject, "broaderTermPartitive"))
                            .chain(self.links(subject, "broaderTermInstantial")),
                    ),
                    narrower_terms: dedup_links(
                        self.links(subject, "narrowerTermGeneral")
                            .into_iter()
                            .chain(self.links(subject, "narrowerTermPartitive"))
                            .chain(self.links(subject, "narrowerTermInstantial")),
                    ),
                    close_matches: self
                        .iris(subject, "closeMatch")
                        .filter_map(external_link)
                        .collect(),
                    definition: self.literals(subject, "definition"),
                    relations: self.relations(subject),
                })
            }
        }
    }

    fn wikipedia(&self, subject: &str) -> Vec<String> {
        let mut urls = Vec::new();
        for url in self
            .iris(subject, "sameAs")
            .chain(self.iris(subject, "page"))
        {
            if is_wikipedia(url) && !urls.iter().any(|known| known == url) {
                urls.push(url.to_owned());
            }
        }
        urls
    }

    fn homepage(&self, subject: &str) -> Vec<String> {
        let mut urls = Vec::new();
        for url in self
            .iris(subject, "page")
            .chain(self.iris(subject, "homepage"))
        {
            if !is_wikipedia(url) && !urls.iter().any(|known| known == url) {
                urls.push(url.to_owned());
            }
        }
        urls
    }

    fn same_as(&self, subject: &str) -> Vec<ExternalLink> {
        let mut seen = HashSet::new();
        self.iris(subject, "sameAs")
            .filter(|url| seen.insert((*url).to_owned()))
            .filter_map(external_link)
            .collect()
    }
}

pub(crate) fn parse_turtle(turtle: &str) -> Result<Record, Error> {
    let graph = Graph::parse(turtle)?;

    let (subject, id_literal) = graph
        .record_subject()
        .ok_or_else(|| Error::Parse("record has no gndIdentifier".to_owned()))?;
    let id: GndId = id_literal
        .parse()
        .map_err(|_| Error::Parse(format!("invalid gndIdentifier {id_literal:?}")))?;

    let preferred_name = graph
        .preferred_name(subject)
        .ok_or_else(|| Error::Parse(format!("record {id} has no preferred name")))?;

    let types = graph.types(subject);
    let Some(category) = types.first().copied().map(EntityType::category) else {
        return Err(Error::Parse(format!(
            "record {id} has no known entity type"
        )));
    };

    let entity = graph.build_entity(subject, &types, category, &preferred_name);

    let described = graph.first_iri(subject, "describedby");
    let meta = RecordMeta {
        created: described
            .and_then(|about| graph.first_literal(about, "created"))
            .map(str::to_owned),
        modified: described
            .and_then(|about| graph.first_literal(about, "modified"))
            .map(str::to_owned),
        description_level: described
            .and_then(|about| graph.first_iri(about, "descriptionLevel"))
            .and_then(fragment)
            .and_then(DescriptionLevel::parse),
        license: described
            .and_then(|about| graph.first_iri(about, "license"))
            .map(str::to_owned),
    };

    Ok(Record {
        id: id.clone(),
        deprecated_ids: dedup_ids(
            graph
                .literals(subject, "deprecatedUri")
                .into_iter()
                .filter_map(|uri| uri.parse::<GndId>().ok())
                .filter(|deprecated| deprecated != &id),
        ),
        types,
        preferred_name,
        variant_names: graph.variant_names(subject),
        same_as: graph.same_as(subject),
        wikipedia: graph.wikipedia(subject),
        homepage: graph.homepage(subject),
        geographic_area_codes: graph
            .iris(subject, "geographicAreaCode")
            .filter_map(fragment)
            .map(str::to_owned)
            .collect(),
        subject_categories: graph
            .iris(subject, "gndSubjectCategory")
            .filter_map(fragment)
            .map(|notation| SubjectCategory {
                notation: notation.to_owned(),
                label: None,
            })
            .collect(),
        biographical_info: graph.literals(subject, "biographicalOrHistoricalInformation"),
        meta,
        source: Backend::Dnb,
        entity,
    })
}

fn subject_key(subject: &NamedOrBlankNode) -> String {
    match subject {
        NamedOrBlankNode::NamedNode(node) => node.as_str().to_owned(),
        NamedOrBlankNode::BlankNode(node) => format!("_:{}", node.as_str()),
    }
}

fn object_value(term: Term) -> Option<Object> {
    Some(match term {
        Term::NamedNode(node) => Object::Iri(node.as_str().to_owned()),
        Term::BlankNode(node) => Object::Blank(format!("_:{}", node.as_str())),
        Term::Literal(literal) => Object::Literal {
            value: literal.value().to_owned(),
            language: literal.language().map(str::to_owned),
        },
        #[allow(unreachable_patterns)]
        _ => return None,
    })
}

fn local(iri: &str) -> &str {
    // GND uses `#` fragments; FOAF and Dublin Core use `/` paths.
    fragment(iri).unwrap_or(iri)
}

fn is_name_predicate(local: &str, prefix: &str) -> bool {
    local.starts_with(prefix) && !local.contains("EntityFor")
}

fn link_from_iri(iri: &str) -> Option<Link> {
    iri.parse().ok().map(|id| Link { id, label: None })
}

fn dedup_ids(values: impl IntoIterator<Item = GndId>) -> Vec<GndId> {
    let mut seen = HashSet::new();
    values
        .into_iter()
        .filter(|id| seen.insert(id.clone()))
        .collect()
}
