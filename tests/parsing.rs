use gnd::{
    Authority, Backend, DescriptionLevel, Entity, EntityCategory, EntityType, Error, GndDate,
    PersonKind, RecordMeta,
};

fn person(record: &gnd::Record) -> &gnd::Person {
    match &record.entity {
        Entity::Person(person) => person,
        other => panic!("expected a person, got {other:?}"),
    }
}

fn corporate(record: &gnd::Record) -> &gnd::CorporateBody {
    match &record.entity {
        Entity::CorporateBody(corporate) => corporate,
        other => panic!("expected a corporate body, got {other:?}"),
    }
}

fn place(record: &gnd::Record) -> &gnd::Place {
    match &record.entity {
        Entity::Place(place) => place,
        other => panic!("expected a place, got {other:?}"),
    }
}

fn work(record: &gnd::Record) -> &gnd::Work {
    match &record.entity {
        Entity::Work(work) => work,
        other => panic!("expected a work, got {other:?}"),
    }
}

fn subject(record: &gnd::Record) -> &gnd::SubjectHeading {
    match &record.entity {
        Entity::SubjectHeading(subject) => subject,
        other => panic!("expected a subject heading, got {other:?}"),
    }
}

fn event(record: &gnd::Record) -> &gnd::ConferenceOrEvent {
    match &record.entity {
        Entity::ConferenceOrEvent(event) => event,
        other => panic!("expected a conference or event, got {other:?}"),
    }
}

fn family(record: &gnd::Record) -> &gnd::Family {
    match &record.entity {
        Entity::Family(family) => family,
        other => panic!("expected a family, got {other:?}"),
    }
}

fn id(value: &str) -> gnd::GndId {
    value.parse().unwrap()
}

#[test]
fn parses_person() {
    let record =
        gnd::Record::from_lobid_json(include_str!("fixtures/lobid/person_132539691.json")).unwrap();

    assert_eq!(record.id.as_str(), "132539691");
    assert_eq!(record.source, Backend::Lobid);
    assert_eq!(record.category(), EntityCategory::Person);
    assert!(record.is_person());
    assert_eq!(
        record.types,
        vec![EntityType::DifferentiatedPerson, EntityType::Person]
    );
    assert_eq!(record.preferred_name, "Manske, Magnus");
    assert_eq!(record.variant_names, ["Manske, M."]);
    assert_eq!(record.geographic_area_codes, ["XA-DE"]);
    assert_eq!(record.wikipedia.len(), 2);
    assert_eq!(
        record.meta.description_level,
        Some(DescriptionLevel::Level3)
    );
    assert_eq!(
        record.meta.license.as_deref(),
        Some("http://creativecommons.org/publicdomain/zero/1.0/")
    );
    assert!(
        record
            .same_as
            .iter()
            .any(|link| link.authority == Some(Authority::Viaf))
    );
    assert!(
        record
            .same_as
            .iter()
            .any(|link| link.authority == Some(Authority::Orcid))
    );

    let person = person(&record);
    assert_eq!(person.kind, PersonKind::Individual);
    assert_eq!(person.forename.as_deref(), Some("Magnus"));
    assert_eq!(person.surname.as_deref(), Some("Manske"));
    assert_eq!(person.gender, [gnd::Gender::Male]);
    assert_eq!(person.date_of_birth, Some(GndDate::Year(1974)));
    assert_eq!(person.date_of_death, None);

    let place_of_birth = person.place_of_birth.as_ref().unwrap();
    assert_eq!(place_of_birth.id.as_str(), "4031483-2");
    assert_eq!(place_of_birth.label.as_deref(), Some("Köln"));

    assert!(person
        .occupations
        .iter()
        .any(|link| link.id.as_str() == "4131826-2" && link.label.as_deref() == Some("Biologe")));
    assert_eq!(person.academic_degrees, ["Dr."]);
    assert!(person.relations.is_empty());
}

#[test]
fn parses_place() {
    let record =
        gnd::Record::from_lobid_json(include_str!("fixtures/lobid/place_4031483-2.json")).unwrap();

    assert_eq!(record.category(), EntityCategory::Place);
    assert_eq!(
        record.types,
        vec![
            EntityType::PlaceOrGeographicName,
            EntityType::TerritorialCorporateBodyOrAdministrativeUnit
        ]
    );
    assert!(record.was_merged_from(&id("2015732-0")));
    assert_eq!(record.homepage, ["https://www.stadt-koeln.de/"]);
    assert_eq!(record.geographic_area_codes, ["XA-DE-NW"]);
    assert!(
        record
            .same_as
            .iter()
            .any(|link| link.authority == Some(Authority::Geonames))
    );

    let place = place(&record);
    assert_eq!(place.coordinates.len(), 1);
    let coordinates = place.coordinates[0];
    assert!((coordinates.longitude - 6.95).abs() < 1e-9);
    assert!((coordinates.latitude - 50.933_333).abs() < 1e-5);
    assert_eq!(
        place.date_of_establishment,
        Some(GndDate::Text("v38".to_owned()))
    );
    assert_eq!(place.abbreviated_name.as_deref(), Some("CCAA"));
}

#[test]
fn parses_corporate_body() {
    let record =
        gnd::Record::from_lobid_json(include_str!("fixtures/lobid/corporate_1020864-1.json"))
            .unwrap();

    assert_eq!(record.category(), EntityCategory::CorporateBody);
    assert_eq!(record.types, vec![EntityType::CorporateBody]);
    assert_eq!(record.deprecated_ids.len(), 2);
    assert_eq!(record.subject_categories[0].notation, "6.6");
    assert_eq!(
        record.subject_categories[0].label.as_deref(),
        Some("Hochschule")
    );

    let corporate = corporate(&record);
    assert_eq!(corporate.date_of_founding, Some(GndDate::Year(1900)));
    assert_eq!(corporate.date_of_termination, Some(GndDate::Year(2021)));
    assert!(
        corporate
            .successors
            .iter()
            .any(|link| link.id.as_str() == "1250431115")
    );
    assert_eq!(corporate.abbreviated_name.as_deref(), Some("ASOR"));
}

#[test]
fn parses_subject_heading() {
    let record =
        gnd::Record::from_lobid_json(include_str!("fixtures/lobid/subject_4128825-7.json"))
            .unwrap();

    assert_eq!(record.category(), EntityCategory::SubjectHeading);
    assert_eq!(
        record.types,
        vec![
            EntityType::SubjectHeadingSensoStricto,
            EntityType::SubjectHeading
        ]
    );

    let subject = subject(&record);
    assert!(
        subject
            .related_terms
            .iter()
            .any(|link| link.id.as_str() == "4396956-2")
    );
    assert!(
        subject
            .broader_terms
            .iter()
            .any(|link| link.id.as_str() == "4114609-8")
    );
    assert!(
        subject
            .close_matches
            .iter()
            .any(|link| link.authority == Some(Authority::Lcnaf))
    );
}

#[test]
fn parses_work() {
    let record =
        gnd::Record::from_lobid_json(include_str!("fixtures/lobid/work_4128140-8.json")).unwrap();

    assert_eq!(record.category(), EntityCategory::Work);
    assert_eq!(record.types, vec![EntityType::Work]);

    let work = work(&record);
    assert_eq!(work.first_authors[0].id.as_str(), "118540238");
    assert_eq!(work.forms[0].label.as_deref(), Some("Drama"));
    assert_eq!(work.language_codes, ["ger"]);
    let period = work.date_of_publication.as_ref().unwrap();
    assert_eq!(period.start, Some(GndDate::Year(1808)));
    assert_eq!(period.end, Some(GndDate::Year(1832)));
    assert!(!work.related_works.is_empty());
    assert!(!work.preceding_works.is_empty());
    assert_eq!(work.using_instructions.len(), 1);
}

#[test]
fn parses_merged_event() {
    let record =
        gnd::Record::from_lobid_json(include_str!("fixtures/lobid/event_1186749938.json")).unwrap();

    assert_eq!(record.category(), EntityCategory::ConferenceOrEvent);
    assert_eq!(record.types, vec![EntityType::ConferenceOrEvent]);
    assert_eq!(record.deprecated_ids, [id("1188347497")]);
    assert!(record.was_merged_from(&id("1188347497")));

    let event = event(&record);
    assert_eq!(event.periods[0].start, Some(GndDate::Date(2018, 9, 7)));
    assert_eq!(event.periods[0].end, Some(GndDate::Date(2018, 9, 9)));
    assert_eq!(event.places[0].id.as_str(), "4049081-6");
    assert_eq!(event.organizers[0].id.as_str(), "2009821-2");
}

#[test]
fn parses_family() {
    let record =
        gnd::Record::from_lobid_json(include_str!("fixtures/lobid/family_11854358X.json")).unwrap();

    assert_eq!(record.category(), EntityCategory::Family);
    assert_eq!(record.types, vec![EntityType::Family]);
    assert_eq!(record.subject_categories.len(), 2);

    let family = family(&record);
    assert_eq!(family.places_of_activity[0].id.as_str(), "4027096-8");
}

#[test]
fn skips_unknown_entity_types() {
    let json = r#"{
        "id": "https://d-nb.info/gnd/1",
        "preferredName": "Example",
        "type": ["AuthorityResource", "Work"]
    }"#;
    let record = gnd::Record::from_lobid_json(json).unwrap();
    assert_eq!(record.types, vec![EntityType::Work]);
}

#[test]
fn rejects_records_without_known_type() {
    let json = r#"{
        "id": "https://d-nb.info/gnd/1",
        "preferredName": "Example",
        "type": ["AuthorityResource"]
    }"#;
    assert!(matches!(
        gnd::Record::from_lobid_json(json),
        Err(Error::Parse(_))
    ));
}

#[test]
fn rejects_records_without_preferred_name() {
    let json = r#"{ "id": "https://d-nb.info/gnd/1", "type": ["Work"] }"#;
    assert!(matches!(
        gnd::Record::from_lobid_json(json),
        Err(Error::Parse(_))
    ));
}

#[test]
fn minimal_record_needs_only_required_fields() {
    let json = r#"{
        "id": "https://d-nb.info/gnd/1",
        "preferredName": "Example",
        "type": ["Work"]
    }"#;
    let record = gnd::Record::from_lobid_json(json).unwrap();
    assert_eq!(record.id.as_str(), "1");
    assert_eq!(record.category(), EntityCategory::Work);
    assert!(record.variant_names.is_empty());
    assert!(record.same_as.is_empty());
    assert_eq!(record.meta, RecordMeta::default());
}

#[cfg(feature = "dnb")]
mod dnb {
    use super::*;
    use gnd::{Entity, GndDate};

    #[test]
    fn parses_individualised_person() {
        let record =
            gnd::Record::from_dnb_turtle(include_str!("fixtures/dnb/person_132539691.ttl"))
                .unwrap();

        assert_eq!(record.id.as_str(), "132539691");
        assert_eq!(record.source, Backend::Dnb);
        assert_eq!(
            record.types,
            vec![EntityType::DifferentiatedPerson, EntityType::Person]
        );
        assert_eq!(record.variant_names, ["Manske, M."]);
        assert_eq!(record.geographic_area_codes, ["XA-DE"]);
        assert_eq!(
            record.wikipedia,
            ["https://de.wikipedia.org/wiki/Magnus_Manske"]
        );
        assert_eq!(record.meta.created.as_deref(), Some("2007-01-25"));
        assert_eq!(
            record.meta.modified.as_deref(),
            Some("2025-07-22T14:52:21.000")
        );
        assert_eq!(
            record.meta.description_level,
            Some(DescriptionLevel::Level3)
        );
        assert!(
            record
                .same_as
                .iter()
                .any(|link| link.authority == Some(Authority::Orcid))
        );

        match &record.entity {
            Entity::Person(person) => {
                assert_eq!(person.kind, PersonKind::Individual);
                assert_eq!(person.forename.as_deref(), Some("Magnus"));
                assert_eq!(person.surname.as_deref(), Some("Manske"));
                assert_eq!(person.gender, [gnd::Gender::Male]);
                assert_eq!(person.date_of_birth, Some(GndDate::Year(1974)));
                let place_of_birth = person.place_of_birth.as_ref().unwrap();
                assert_eq!(place_of_birth.id.as_str(), "4031483-2");
                assert_eq!(place_of_birth.label, None);
                assert!(
                    person
                        .occupations
                        .iter()
                        .any(|link| link.id.as_str() == "4131826-2" && link.label.is_none())
                );
                assert_eq!(person.academic_degrees, ["Dr."]);
            }
            other => panic!("expected a person, got {other:?}"),
        }
    }

    #[test]
    fn parses_name_placeholder() {
        let record =
            gnd::Record::from_dnb_turtle(include_str!("fixtures/dnb/placeholder_151594996.ttl"))
                .unwrap();

        assert_eq!(record.id.as_str(), "151594996");
        assert_eq!(record.category(), EntityCategory::Person);
        assert!(record.is_person());
        assert_eq!(
            record.types,
            vec![EntityType::UndifferentiatedPerson, EntityType::Person]
        );
        assert_eq!(record.preferred_name, "Lebreton, Maria Magdalena");
        assert_eq!(
            record.meta.description_level,
            Some(DescriptionLevel::Level6)
        );

        match &record.entity {
            Entity::NamePlaceholder(placeholder) => {
                assert_eq!(placeholder.name, "Lebreton, Maria Magdalena");
                assert_eq!(placeholder.forename.as_deref(), Some("Maria Magdalena"));
                assert_eq!(placeholder.surname.as_deref(), Some("Lebreton"));
            }
            other => panic!("expected a name placeholder, got {other:?}"),
        }
    }

    #[test]
    fn parses_merged_event() {
        let record =
            gnd::Record::from_dnb_turtle(include_str!("fixtures/dnb/event_1186749938.ttl"))
                .unwrap();

        assert_eq!(record.types, vec![EntityType::ConferenceOrEvent]);
        assert!(record.was_merged_from(&id("1188347497")));
        assert_eq!(record.same_as.len(), 1);
        assert_eq!(record.same_as[0].authority, Some(Authority::Viaf));

        match &record.entity {
            Entity::ConferenceOrEvent(event) => {
                assert_eq!(event.periods[0].start, Some(GndDate::Date(2018, 9, 7)));
                assert_eq!(event.periods[0].end, Some(GndDate::Date(2018, 9, 9)));
                assert_eq!(event.places[0].id.as_str(), "4049081-6");
                assert_eq!(event.places[0].label, None);
            }
            other => panic!("expected an event, got {other:?}"),
        }
    }

    #[test]
    fn parses_place() {
        let record =
            gnd::Record::from_dnb_turtle(include_str!("fixtures/dnb/place_4031483-2.ttl")).unwrap();

        assert_eq!(record.category(), EntityCategory::Place);
        assert_eq!(
            record.types,
            vec![
                EntityType::PlaceOrGeographicName,
                EntityType::TerritorialCorporateBodyOrAdministrativeUnit
            ]
        );
        assert!(record.was_merged_from(&id("2015732-0")));
        assert_eq!(record.homepage, ["https://www.stadt-koeln.de/"]);

        match &record.entity {
            Entity::Place(place) => {
                assert_eq!(place.coordinates.len(), 1);
                assert!((place.coordinates[0].longitude - 6.95).abs() < 1e-9);
                assert_eq!(place.abbreviated_name.as_deref(), Some("CCAA"));
            }
            other => panic!("expected a place, got {other:?}"),
        }
    }

    #[test]
    fn parses_corporate_body() {
        let record =
            gnd::Record::from_dnb_turtle(include_str!("fixtures/dnb/corporate_1020864-1.ttl"))
                .unwrap();

        assert_eq!(record.types, vec![EntityType::CorporateBody]);
        match &record.entity {
            Entity::CorporateBody(corporate) => {
                assert_eq!(corporate.date_of_founding, Some(GndDate::Year(1900)));
                assert_eq!(corporate.date_of_termination, Some(GndDate::Year(2021)));
                assert_eq!(corporate.abbreviated_name.as_deref(), Some("ASOR"));
                assert!(
                    corporate
                        .successors
                        .iter()
                        .any(|link| link.id.as_str() == "1250431115")
                );
            }
            other => panic!("expected a corporate body, got {other:?}"),
        }
    }

    #[test]
    fn preserves_variant_name_languages() {
        let record =
            gnd::Record::from_dnb_turtle(include_str!("fixtures/dnb/person_1089683332.ttl"))
                .unwrap();

        assert_eq!(record.preferred_name, "Muraishi, Masayuki");
        assert_eq!(record.variant_names.len(), 4);
        assert!(record
            .variant_names
            .iter()
            .any(|name| name.as_str() == "村石, 正行" && name.language.as_deref() == Some("ja")));
        assert!(record.variant_names.iter().any(|name| {
            name.as_str() == "ムライシ, マサユキ"
                && name
                    .language
                    .as_deref()
                    .is_some_and(|language| language.eq_ignore_ascii_case("und-Kana"))
        }));
        assert!(
            record
                .variant_names
                .iter()
                .all(|name| !name.matches_language("de"))
        );

        let untagged = gnd::LocalizedName::new("Muraishi, M.", None);
        assert!(untagged.matches_language("de"));
        let german = gnd::LocalizedName::new("Muraishi, M.", Some("de-DE".to_owned()));
        assert!(german.matches_language("de"));
    }

    #[test]
    fn parses_relations_and_blank_node_lists() {
        let ttl = r#"
@prefix gndo: <https://d-nb.info/standards/elementset/gnd#> .
@prefix agrelon: <https://d-nb.info/standards/elementset/agrelon#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .

<https://d-nb.info/gnd/1> a gndo:DifferentiatedPerson;
  gndo:gndIdentifier "1";
  gndo:preferredNameForThePerson "Example";
  agrelon:hasChild <https://d-nb.info/gnd/2>;
  agrelon:hasSibling _:siblings .

_:siblings a rdf:Seq;
  rdf:_2 <https://d-nb.info/gnd/4>;
  rdf:_1 <https://d-nb.info/gnd/3> .
"#;
        let record = gnd::Record::from_dnb_turtle(ttl).unwrap();
        let Entity::Person(person) = &record.entity else {
            panic!("expected a person");
        };

        assert!(person.relations.iter().any(|relation| {
            relation.kind == gnd::RelationKind::HasChild && relation.target.id.as_str() == "2"
        }));
        let siblings: Vec<&str> = person
            .relations
            .iter()
            .filter(|relation| relation.kind == gnd::RelationKind::HasSibling)
            .map(|relation| relation.target.id.as_str())
            .collect();
        assert_eq!(siblings, ["3", "4"]);
    }

    #[test]
    fn person_fields_match_across_backends() {
        let lobid =
            gnd::Record::from_lobid_json(include_str!("fixtures/lobid/person_132539691.json"))
                .unwrap();
        let dnb = gnd::Record::from_dnb_turtle(include_str!("fixtures/dnb/person_132539691.ttl"))
            .unwrap();

        assert_eq!(lobid.id, dnb.id);
        assert_eq!(lobid.types, dnb.types);
        assert_eq!(lobid.preferred_name, dnb.preferred_name);
        assert_eq!(lobid.variant_names, dnb.variant_names);
        assert_eq!(lobid.geographic_area_codes, dnb.geographic_area_codes);
        assert_eq!(lobid.meta.description_level, dnb.meta.description_level);

        let (Entity::Person(lobid), Entity::Person(dnb)) = (&lobid.entity, &dnb.entity) else {
            panic!("both records should be persons");
        };
        assert_eq!(lobid.kind, dnb.kind);
        assert_eq!(lobid.forename, dnb.forename);
        assert_eq!(lobid.surname, dnb.surname);
        assert_eq!(lobid.gender, dnb.gender);
        assert_eq!(lobid.date_of_birth, dnb.date_of_birth);
        assert_eq!(
            lobid.place_of_birth.as_ref().map(|link| &link.id),
            dnb.place_of_birth.as_ref().map(|link| &link.id)
        );
        assert_eq!(
            lobid
                .occupations
                .iter()
                .map(|link| &link.id)
                .collect::<Vec<_>>(),
            dnb.occupations
                .iter()
                .map(|link| &link.id)
                .collect::<Vec<_>>()
        );
        assert_eq!(lobid.academic_degrees, dnb.academic_degrees);
        assert_eq!(lobid.relations, dnb.relations);
    }
}
