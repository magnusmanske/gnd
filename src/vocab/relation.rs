iri_enum! {
    /// Common relationship properties from GND (gndo) and agrelon.
    ///
    /// Unknown relationship properties are skipped when parsing a record.
    pub enum RelationKind {
        HasParent => "https://d-nb.info/standards/elementset/agrelon#hasParent",
        HasChild => "https://d-nb.info/standards/elementset/agrelon#hasChild",
        HasSpouse => "https://d-nb.info/standards/elementset/agrelon#hasSpouse",
        HasSibling => "https://d-nb.info/standards/elementset/agrelon#hasSibling",
        HasGrandparent => "https://d-nb.info/standards/elementset/agrelon#hasGrandparent",
        HasGrandchild => "https://d-nb.info/standards/elementset/agrelon#hasGrandchild",
        HasAncestor => "https://d-nb.info/standards/elementset/agrelon#hasAncestor",
        HasDescendant => "https://d-nb.info/standards/elementset/agrelon#hasDescendant",
        HasAuntUncle => "https://d-nb.info/standards/elementset/agrelon#hasAuntUncle",
        HasNephewNiece => "https://d-nb.info/standards/elementset/agrelon#hasNephewNiece",
        HasCousin => "https://d-nb.info/standards/elementset/agrelon#hasCousin",
        HasInLaw => "https://d-nb.info/standards/elementset/agrelon#hasInLaw",
        HasTeacher => "https://d-nb.info/standards/elementset/agrelon#hasTeacher",
        HasStudent => "https://d-nb.info/standards/elementset/agrelon#hasStudent",
        HasFriend => "https://d-nb.info/standards/elementset/agrelon#hasFriend",
        HasColleague => "https://d-nb.info/standards/elementset/agrelon#hasColleague",
        HasPartner => "https://d-nb.info/standards/elementset/agrelon#hasPartner",
        HasAffiliation => "https://d-nb.info/standards/elementset/agrelon#hasAffiliation",

        HasMember => "https://d-nb.info/standards/elementset/gnd#hasMember",
        IsMemberOf => "https://d-nb.info/standards/elementset/gnd#isMemberOf",
        HasPredecessor => "https://d-nb.info/standards/elementset/gnd#hasPredecessor",
        HasSuccessor => "https://d-nb.info/standards/elementset/gnd#hasSuccessor",
        HasSuperior => "https://d-nb.info/standards/elementset/gnd#hasSuperior",
        HasSubordinate => "https://d-nb.info/standards/elementset/gnd#hasSubordinate",
        HasPart => "https://d-nb.info/standards/elementset/gnd#hasPart",
        IsPartOf => "https://d-nb.info/standards/elementset/gnd#isPartOf",
        HasRelated => "https://d-nb.info/standards/elementset/gnd#hasRelated",
        RelatedTo => "https://d-nb.info/standards/elementset/gnd#relatedTo",
        HasContinuation => "https://d-nb.info/standards/elementset/gnd#hasContinuation",
        IsContinuationOf => "https://d-nb.info/standards/elementset/gnd#isContinuationOf",
    }
}
