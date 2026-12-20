use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

iri_enum! {
    /// Classes from the GND ontology that can appear in a record's `type` list.
    pub enum EntityType {
        Person => "https://d-nb.info/standards/elementset/gnd#Person",
        DifferentiatedPerson => "https://d-nb.info/standards/elementset/gnd#DifferentiatedPerson",
        UndifferentiatedPerson => "https://d-nb.info/standards/elementset/gnd#UndifferentiatedPerson",
        Pseudonym => "https://d-nb.info/standards/elementset/gnd#Pseudonym",
        CollectivePseudonym => "https://d-nb.info/standards/elementset/gnd#CollectivePseudonym",
        RoyalOrMemberOfARoyalHouse => "https://d-nb.info/standards/elementset/gnd#RoyalOrMemberOfARoyalHouse",
        LiteraryOrLegendaryCharacter => "https://d-nb.info/standards/elementset/gnd#LiteraryOrLegendaryCharacter",
        Gods => "https://d-nb.info/standards/elementset/gnd#Gods",
        Spirits => "https://d-nb.info/standards/elementset/gnd#Spirits",
        GroupOfPersons => "https://d-nb.info/standards/elementset/gnd#GroupOfPersons",

        Family => "https://d-nb.info/standards/elementset/gnd#Family",

        CorporateBody => "https://d-nb.info/standards/elementset/gnd#CorporateBody",
        TerritorialCorporateBodyOrAdministrativeUnit => "https://d-nb.info/standards/elementset/gnd#TerritorialCorporateBodyOrAdministrativeUnit",
        OrganOfCorporateBody => "https://d-nb.info/standards/elementset/gnd#OrganOfCorporateBody",
        Company => "https://d-nb.info/standards/elementset/gnd#Company",
        MusicalCorporateBody => "https://d-nb.info/standards/elementset/gnd#MusicalCorporateBody",
        ReligiousCorporateBody => "https://d-nb.info/standards/elementset/gnd#ReligiousCorporateBody",
        ReligiousAdministrativeUnit => "https://d-nb.info/standards/elementset/gnd#ReligiousAdministrativeUnit",
        ProjectOrProgram => "https://d-nb.info/standards/elementset/gnd#ProjectOrProgram",
        FictiveCorporateBody => "https://d-nb.info/standards/elementset/gnd#FictiveCorporateBody",
        ReligiousTerritory => "https://d-nb.info/standards/elementset/gnd#ReligiousTerritory",

        ConferenceOrEvent => "https://d-nb.info/standards/elementset/gnd#ConferenceOrEvent",
        SeriesOfConferenceOrEvent => "https://d-nb.info/standards/elementset/gnd#SeriesOfConferenceOrEvent",
        Congress => "https://d-nb.info/standards/elementset/gnd#Congress",
        Exhibition => "https://d-nb.info/standards/elementset/gnd#Exhibition",

        PlaceOrGeographicName => "https://d-nb.info/standards/elementset/gnd#PlaceOrGeographicName",
        BuildingOrMemorial => "https://d-nb.info/standards/elementset/gnd#BuildingOrMemorial",
        NaturalGeographicUnit => "https://d-nb.info/standards/elementset/gnd#NaturalGeographicUnit",
        ExtraterrestrialPlace => "https://d-nb.info/standards/elementset/gnd#ExtraterrestrialPlace",
        MemberState => "https://d-nb.info/standards/elementset/gnd#MemberState",

        Work => "https://d-nb.info/standards/elementset/gnd#Work",
        Expression => "https://d-nb.info/standards/elementset/gnd#Expression",
        Manuscript => "https://d-nb.info/standards/elementset/gnd#Manuscript",
        MusicalWork => "https://d-nb.info/standards/elementset/gnd#MusicalWork",
        Collection => "https://d-nb.info/standards/elementset/gnd#Collection",
        FictitiousWork => "https://d-nb.info/standards/elementset/gnd#FictitiousWork",

        SubjectHeading => "https://d-nb.info/standards/elementset/gnd#SubjectHeading",
        SubjectHeadingSensoStricto => "https://d-nb.info/standards/elementset/gnd#SubjectHeadingSensoStricto",
        NomenclatureInBiologyOrChemistry => "https://d-nb.info/standards/elementset/gnd#NomenclatureInBiologyOrChemistry",
        SoftwareProduct => "https://d-nb.info/standards/elementset/gnd#SoftwareProduct",
        ProductNameOrBrandName => "https://d-nb.info/standards/elementset/gnd#ProductNameOrBrandName",
        Language => "https://d-nb.info/standards/elementset/gnd#Language",
        HistoricSingleEventOrEra => "https://d-nb.info/standards/elementset/gnd#HistoricSingleEventOrEra",
        EthnographicName => "https://d-nb.info/standards/elementset/gnd#EthnographicName",
        CharactersOrMorphemes => "https://d-nb.info/standards/elementset/gnd#CharactersOrMorphemes",
        MeansOfTransportWithIndividualName => "https://d-nb.info/standards/elementset/gnd#MeansOfTransportWithIndividualName",
    }
}

impl EntityType {
    /// The coarse category this class belongs to.
    pub const fn category(self) -> EntityCategory {
        use EntityType::*;
        match self {
            Person
            | DifferentiatedPerson
            | UndifferentiatedPerson
            | Pseudonym
            | CollectivePseudonym
            | RoyalOrMemberOfARoyalHouse
            | LiteraryOrLegendaryCharacter
            | Gods
            | Spirits => EntityCategory::Person,

            Family => EntityCategory::Family,

            CorporateBody
            | OrganOfCorporateBody
            | Company
            | MusicalCorporateBody
            | ReligiousCorporateBody
            | ReligiousAdministrativeUnit
            | ProjectOrProgram
            | FictiveCorporateBody
            | ReligiousTerritory => EntityCategory::CorporateBody,

            ConferenceOrEvent | SeriesOfConferenceOrEvent | Congress | Exhibition => {
                EntityCategory::ConferenceOrEvent
            }

            PlaceOrGeographicName
            | TerritorialCorporateBodyOrAdministrativeUnit
            | BuildingOrMemorial
            | NaturalGeographicUnit
            | ExtraterrestrialPlace
            | MemberState => EntityCategory::Place,

            Work | Expression | Manuscript | MusicalWork | Collection | FictitiousWork => {
                EntityCategory::Work
            }

            SubjectHeading
            | SubjectHeadingSensoStricto
            | NomenclatureInBiologyOrChemistry
            | SoftwareProduct
            | ProductNameOrBrandName
            | Language
            | HistoricSingleEventOrEra
            | EthnographicName
            | CharactersOrMorphemes
            | MeansOfTransportWithIndividualName
            | GroupOfPersons => EntityCategory::SubjectHeading,
        }
    }

    /// How specific this class is. Higher values are more specific, so the
    /// most specific type can be picked without relying on source ordering.
    pub const fn specificity(self) -> u8 {
        use EntityType::*;
        match self {
            Person | Family | CorporateBody | ConferenceOrEvent | Work | SubjectHeading => 10,
            TerritorialCorporateBodyOrAdministrativeUnit => 15,

            DifferentiatedPerson
            | UndifferentiatedPerson
            | OrganOfCorporateBody
            | Company
            | MusicalCorporateBody
            | ReligiousCorporateBody
            | ReligiousAdministrativeUnit
            | ProjectOrProgram
            | FictiveCorporateBody
            | ReligiousTerritory
            | SeriesOfConferenceOrEvent
            | Congress
            | Exhibition
            | PlaceOrGeographicName
            | Expression
            | Manuscript
            | MusicalWork
            | Collection
            | FictitiousWork
            | SubjectHeadingSensoStricto
            | NomenclatureInBiologyOrChemistry
            | SoftwareProduct
            | ProductNameOrBrandName
            | Language
            | HistoricSingleEventOrEra
            | EthnographicName
            | CharactersOrMorphemes
            | MeansOfTransportWithIndividualName
            | GroupOfPersons => 20,

            Pseudonym
            | CollectivePseudonym
            | RoyalOrMemberOfARoyalHouse
            | LiteraryOrLegendaryCharacter
            | Gods
            | Spirits
            | BuildingOrMemorial
            | NaturalGeographicUnit
            | ExtraterrestrialPlace
            | MemberState => 30,
        }
    }

    /// Direct superclasses, used to enrich backends that only serve the most
    /// specific class (DNB Turtle).
    pub fn supertypes(self) -> &'static [Self] {
        use EntityType::*;
        match self {
            DifferentiatedPerson | UndifferentiatedPerson => &[Person],
            Pseudonym
            | CollectivePseudonym
            | RoyalOrMemberOfARoyalHouse
            | LiteraryOrLegendaryCharacter
            | Gods
            | Spirits => &[DifferentiatedPerson, Person],
            GroupOfPersons => &[SubjectHeading],

            OrganOfCorporateBody
            | Company
            | MusicalCorporateBody
            | ReligiousCorporateBody
            | ReligiousAdministrativeUnit
            | ProjectOrProgram
            | FictiveCorporateBody
            | ReligiousTerritory => &[CorporateBody],
            TerritorialCorporateBodyOrAdministrativeUnit => &[PlaceOrGeographicName],

            SeriesOfConferenceOrEvent | Congress | Exhibition => &[ConferenceOrEvent],

            BuildingOrMemorial | NaturalGeographicUnit | ExtraterrestrialPlace | MemberState => {
                &[PlaceOrGeographicName]
            }

            Expression | Manuscript | MusicalWork | Collection | FictitiousWork => &[Work],

            SubjectHeadingSensoStricto
            | NomenclatureInBiologyOrChemistry
            | SoftwareProduct
            | ProductNameOrBrandName
            | Language
            | HistoricSingleEventOrEra
            | EthnographicName
            | CharactersOrMorphemes
            | MeansOfTransportWithIndividualName => &[SubjectHeading],

            Person
            | Family
            | CorporateBody
            | ConferenceOrEvent
            | PlaceOrGeographicName
            | Work
            | SubjectHeading => &[],
        }
    }

    /// Sorts a source type list by specificity (most specific first) and
    /// removes duplicates and unknown values.
    pub(crate) fn normalise(values: impl IntoIterator<Item = EntityType>) -> Vec<Self> {
        let mut types: Vec<Self> = values.into_iter().collect();
        types.sort_by_key(|entity_type| std::cmp::Reverse(entity_type.specificity()));
        types.dedup();
        types
    }
}

/// The coarse top-level category of a GND record.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntityCategory {
    Person,
    Family,
    CorporateBody,
    ConferenceOrEvent,
    Place,
    Work,
    SubjectHeading,
}

impl EntityCategory {
    pub const ALL: &'static [Self] = &[
        Self::Person,
        Self::Family,
        Self::CorporateBody,
        Self::ConferenceOrEvent,
        Self::Place,
        Self::Work,
        Self::SubjectHeading,
    ];

    /// The IRI of the category's base class.
    pub const fn iri(self) -> &'static str {
        match self {
            Self::Person => "https://d-nb.info/standards/elementset/gnd#Person",
            Self::Family => "https://d-nb.info/standards/elementset/gnd#Family",
            Self::CorporateBody => "https://d-nb.info/standards/elementset/gnd#CorporateBody",
            Self::ConferenceOrEvent => {
                "https://d-nb.info/standards/elementset/gnd#ConferenceOrEvent"
            }
            Self::Place => "https://d-nb.info/standards/elementset/gnd#PlaceOrGeographicName",
            Self::Work => "https://d-nb.info/standards/elementset/gnd#Work",
            Self::SubjectHeading => "https://d-nb.info/standards/elementset/gnd#SubjectHeading",
        }
    }

    /// A human-readable name.
    pub const fn local_name(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Family => "Family",
            Self::CorporateBody => "CorporateBody",
            Self::ConferenceOrEvent => "ConferenceOrEvent",
            Self::Place => "Place",
            Self::Work => "Work",
            Self::SubjectHeading => "SubjectHeading",
        }
    }

    /// Parses a category name or base-class IRI.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let local = value.rsplit_once('#').map_or(value, |(_, local)| local);
        match local {
            "Person" => Some(Self::Person),
            "Family" => Some(Self::Family),
            "CorporateBody" => Some(Self::CorporateBody),
            "ConferenceOrEvent" => Some(Self::ConferenceOrEvent),
            "Place" | "PlaceOrGeographicName" => Some(Self::Place),
            "Work" => Some(Self::Work),
            "SubjectHeading" => Some(Self::SubjectHeading),
            _ => None,
        }
    }
}

impl fmt::Display for EntityCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.local_name())
    }
}

impl FromStr for EntityCategory {
    type Err = crate::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
            .ok_or_else(|| crate::Error::Parse(format!("unknown EntityCategory: {value}")))
    }
}

impl Serialize for EntityCategory {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.local_name())
    }
}

impl<'de> Deserialize<'de> for EntityCategory {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown EntityCategory: {value}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_local_names_and_iris() {
        assert_eq!(
            EntityType::parse("DifferentiatedPerson"),
            Some(EntityType::DifferentiatedPerson)
        );
        assert_eq!(
            EntityType::parse(EntityType::Work.iri()),
            Some(EntityType::Work)
        );
        assert_eq!(EntityType::parse("AuthorityResource"), None);
    }

    #[test]
    fn sorts_most_specific_first() {
        let types = EntityType::normalise([
            EntityType::Person,
            EntityType::DifferentiatedPerson,
            EntityType::Person,
        ]);
        assert_eq!(
            types,
            vec![EntityType::DifferentiatedPerson, EntityType::Person]
        );
    }

    #[test]
    fn categories_are_stable() {
        assert_eq!(
            EntityType::DifferentiatedPerson.category(),
            EntityCategory::Person
        );
        assert_eq!(
            EntityType::TerritorialCorporateBodyOrAdministrativeUnit.category(),
            EntityCategory::Place
        );
    }
}
