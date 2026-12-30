iri_enum! {
    /// Cataloguing level (`description-level#1` … `#7`).
    pub enum DescriptionLevel {
        Level1 => "https://d-nb.info/standards/vocab/gnd/description-level#1",
        Level2 => "https://d-nb.info/standards/vocab/gnd/description-level#2",
        Level3 => "https://d-nb.info/standards/vocab/gnd/description-level#3",
        Level4 => "https://d-nb.info/standards/vocab/gnd/description-level#4",
        Level5 => "https://d-nb.info/standards/vocab/gnd/description-level#5",
        Level6 => "https://d-nb.info/standards/vocab/gnd/description-level#6",
        Level7 => "https://d-nb.info/standards/vocab/gnd/description-level#7",
    }
}

impl DescriptionLevel {
    /// The numeric level, 1–7.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Level1 => 1,
            Self::Level2 => 2,
            Self::Level3 => 3,
            Self::Level4 => 4,
            Self::Level5 => 5,
            Self::Level6 => 6,
            Self::Level7 => 7,
        }
    }
}
