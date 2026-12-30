# `gnd` – planning document

A Rust library for **read-only** access to the *Gemeinsame Normdatei* (GND), the
authority file maintained by the Deutsche Nationalbibliothek (DNB).
Records are identified by GND IDs such as `132539691`
(`https://d-nb.info/gnd/132539691`).

Status: implemented (v0.1.0). See `README.md` for usage.

---

## 1. Goals and non-goals

**Goals**
- Fetch a single GND record by ID and return a **typed, always-valid domain object**.
- Handle **merged (deprecated) IDs** explicitly.
- Distinguish **individualised persons** from **name placeholders**.
- Search GND (by name, type, …) and page through results.
- Encode frequently used GND constants as **Rust enums**.
- **Pluggable backends**: lobid now, direct DNB access later, selectable by the
  end user with one builder call.
- Parse offline data (fixtures, bulk dumps) with the same code path as online data.
- Small, safe (`#![forbid(unsafe_code)]`), panic-free, well-tested.

**Non-goals (for now)**
- Writing/editing GND data.
- Wikidata mapping (that stays in `auth2wd`; this crate should be usable *by* `auth2wd`).
- A full RDF/OWL model of the GND ontology.
- A CLI or web service.

---

## 2. Data sources

| Source | Format | Pros | Cons |
|---|---|---|---|
| **lobid-gnd** `https://lobid.org/gnd/{id}.json` (hbz) | Compact JSON-LD (plain JSON) | Clean short keys; linked entities carry **labels** (`{"id": …, "label": "Köln"}`); search API with paging; bulk dumps in the same format; maps 1:1 onto serde structs | Third party; short update delay (daily); **does not serve name-placeholder persons** (see §2.2); returns **HTTP 500 for unknown IDs** instead of 404 |
| **DNB Linked Data** `https://d-nb.info/gnd/{id}/about/lds.{ttl,rdf,jsonld}` | Turtle, RDF/XML, JSON-LD (expanded) | Authoritative, current, **complete** (incl. name placeholders); proper 404 | Needs an RDF parser; linked entities have **no labels**; ordered lists as blank-node `rdf:Seq` |
| **DNB SRU** `https://services.dnb.de/sru/authorities` | MARC21-xml, RDF, PICA | Authoritative CQL search | Verbose formats; not planned |

lobid JSON keys are (almost) the local names of the GND ontology properties
(`dateOfBirth` ↔ `gndo:dateOfBirth`), so both backends map naturally onto
the same domain model.

### 2.1 Merged / deprecated IDs (verified 2026-12-11)

When two records are merged, the old ID becomes deprecated. Example:
`1188347497` was merged into `1186749938`.

- **lobid**: `GET /gnd/1188347497.json` → `301 Location: /gnd/1186749938?format=json`.
  The target record lists `"deprecatedUri": ["https://d-nb.info/gnd/1188347497"]`.
- **DNB**: `GET /gnd/1188347497/about/lds.ttl` → `301 Location: /gnd/1186749938/about/lds.ttl`.
  The target record contains `dnbt:deprecatedUri "https://d-nb.info/gnd/1188347497"`
  (plus `owl:sameAs` and `gndo:oldAuthorityNumber "(DE-588)1188347497"`).
- Unknown ID: DNB → `404`; lobid → `500` (a lobid bug; worth reporting to hbz).

Both backends behave the same, so handling is backend-independent:

- `client.get(&id)` follows the redirect (limited to **same host, max 3 hops**
  via a custom `reqwest` redirect policy, for safety) and returns the current
  record. `record.id` is the canonical ID; `record.deprecated_ids` lists all
  merged IDs. `record.was_merged_from(&id) -> bool` is a convenience helper.
- `client.resolve(&id) -> Result<IdStatus>` does **one request without following
  redirects** and reads the `Location` header, without downloading or parsing
  the record. Useful for bulk ID cleanup (e.g. Wikidata maintenance):

  ```rust
  #[non_exhaustive]
  pub enum IdStatus {
      Current,              // 200
      Merged { into: GndId },// 301 → target ID parsed from Location
      NotFound,             // 404 (or lobid's 500, see below)
  }
  ```
- Redirect chains (A → B → C) are followed in `get`; `resolve` reports only the
  first hop, `resolve_final` (if needed) follows to the end.

### 2.2 Individualised persons vs. name placeholders (verified 2026-12-11)

GND distinguishes:
- **Individualised person** ("Tp"): `gndo:DifferentiatedPerson` and its
  sub-classes (`Pseudonym`, `CollectivePseudonym`, `RoyalOrMemberOfARoyalHouse`,
  `LiteraryOrLegendaryCharacter`, `Gods`, `Spirits`). A specific person with
  biographical data.
- **Name placeholder** ("Tn"): `gndo:UndifferentiatedPerson`. Only a name that
  may stand for several people. No new ones are created since 2020, but
  hundreds of thousands still exist (e.g. `151594996`, `187569541`).

Findings: DNB serves Tn records normally (type `gndo:UndifferentiatedPerson`,
names, description level 6). **lobid does not index them at all**: a lookup
returns 500, the same as a nonexistent ID. Note that lobid's `type` arrays are
not ordered consistently, and sub-classes like `CollectivePseudonym` do not
always list `DifferentiatedPerson` too. So the category must be derived from the
most specific known type, not from array order.

Modelled as **separate `Entity` variants** so a placeholder can never be
mistaken for a specific person (parse, don't validate):

```rust
Entity::Person(Person)                    // individualised; full biographical fields
Entity::NamePlaceholder(NamePlaceholder)  // names (+ forename/surname) only
```

Both report `EntityCategory::Person`, and `Record::is_person()` is true for
both. `Person` also has `kind: PersonKind` (`Individual`, `Pseudonym`,
`CollectivePseudonym`, `Royal`, `LiteraryCharacter`, `Deity`, `Spirit`).

Consequence: to get name placeholders, users need the DNB backend or the
lobid → DNB fallback (§4.1).

---

## 3. Existing crates

There is **no existing GND / lobid / DNB authority crate** on crates.io
(searched: `gnd`, `lobid`, `dnb`, `viaf`, `authority file`).

| Crate | Use |
|---|---|
| `reqwest` (0.13, `json`, `rustls`) | HTTP client |
| `serde`, `serde_json` | Deserialising lobid JSON; `Serialize` on public types |
| `thiserror` (2) | Library error type (no `anyhow` in a library) |
| `oxttl` (feature `dnb`) | Turtle parsing for the DNB backend (Oxigraph family, lighter than `sophia`) |
| dev: `tokio`, `wiremock` | Async tests against a mock server |

Related but not needed now: `isni` (ISNI/ORCID validation), `marc21`,
`pica-record` (MARC21/PICA+ from DNB).

Deliberately **not** used: `anyhow`, `regex` (ID parsing by hand), `chrono`
(GND dates are often partial/fuzzy; see §5.4), `async-trait` (enum dispatch
instead, see §4.1).

---

## 4. Library interface

Patterns from widely used API-client crates (`reqwest`, `octocrab`,
`aws-sdk-*`): a cheap-to-clone `Client` with a builder, typed IDs, request
builders for multi-parameter calls, one error enum, `#[non_exhaustive]` on
public enums and structs.

```rust
use gnd::{Client, GndId, Entity, EntityType};

let client = Client::new();                         // lobid, default user agent
let id: GndId = "132539691".parse()?;               // parse, don't validate
let record = client.get(&id).await?;                // -> Result<Record, gnd::Error>

match &record.entity {
    Entity::Person(p) => println!("{:?} {:?}", p.date_of_birth, p.gender),
    Entity::NamePlaceholder(n) => println!("placeholder: {}", n.name),
    _ => {}
}

let status = client.resolve(&"1188347497".parse()?).await?; // IdStatus::Merged { into: 1186749938 }

let hits = client
    .search("Manske")
    .entity_type(EntityType::DifferentiatedPerson)
    .size(20)
    .send()
    .await?;                                        // -> SearchResult { total, records }

// Offline: same parsers, no network
let record = gnd::Record::from_lobid_json(json_str)?;
let record = gnd::Record::from_dnb_turtle(ttl_str)?;   // feature "dnb"
```

### 4.1 Backends (user-configurable)

```rust
#[non_exhaustive]
pub enum Backend {
    Lobid,                        // default
    #[cfg(feature = "dnb")]
    Dnb,
}

let client = Client::builder()
    .backend(Backend::Dnb)                // use DNB directly
    .fallback(Backend::Dnb)               // or: lobid first, DNB if lobid can't deliver
    .base_url(Backend::Lobid, "http://127.0.0.1:1234")  // tests / mirrors
    .user_agent("my-tool/1.0")
    .http_client(reqwest_client)          // share an existing reqwest::Client
    .build()?;
```

- One builder call switches the backend; the returned `Record` type is identical.
  `record.source: Backend` tells where it came from.
- **Fallback**: on lobid `404`/`500` for `get`/`resolve`, retry with the fallback
  backend. This makes name placeholders available while keeping lobid's labels
  for everything else, and turns lobid's ambiguous 500 into a definite answer.
- Without a fallback, lobid's 500 on `get` is reported as `Error::Status(500)`
  (not `NotFound`, since it may be a real server error). Documented clearly.
- Internally: `enum` dispatch over a small private `Fetcher` per backend
  (`fetch(id) -> bytes`, `parse(bytes) -> Record`, `url(id)`). No trait objects,
  no `async-trait`. Adding a backend = one module + one enum variant.
- **Search** is lobid-only. With `Backend::Dnb` (no lobid), `search()` returns
  `Error::Unsupported` rather than silently querying a third party. DNB SRU
  search could be added later as a separate feature.
- DNB records have no labels for linked entities: `Link.label` is `None`.
  No automatic per-link lookups (they would multiply requests); users can call
  `get` on a `Link` if they need details.
- Async only for v0.1; a `blocking` feature can follow if requested.

### Module layout

```
src/
  lib.rs            // re-exports, crate docs, #![forbid(unsafe_code)]
  error.rs          // Error
  id.rs             // GndId, IdStatus
  client.rs         // Client, ClientBuilder, Backend, SearchRequest, redirect policy
  backend/
    lobid.rs        // private serde DTOs + TryFrom<Dto> for Record
    dnb.rs          // feature "dnb": Turtle -> Record
  model/
    mod.rs          // Record, Entity, Link, RecordMeta
    person.rs       // Person, PersonKind, NamePlaceholder
    corporate.rs    // CorporateBody, ConferenceOrEvent
    place.rs        // Place
    work.rs         // Work
    subject.rs      // SubjectHeading
    family.rs
  vocab/            // enums for GND constants
  date.rs           // GndDate, Period
tests/
  fixtures/         // real lobid JSON and DNB Turtle, one per entity category
```

---

## 5. Data model

### 5.1 Parse, don't validate

Two layers:
1. **Private backend DTOs** mirror the source format. Never exposed.
2. **Public domain types** built via `TryFrom`. Construction fails with
   `Error::Parse` if invariants do not hold (no ID, no preferred name, no known
   top-level type). Once you have a `Record`, it is valid.

Single-valued fields that sources wrap in arrays become `Option<T>`;
genuinely multi-valued ones stay `Vec<T>`.

### 5.2 Core types

```rust
pub struct GndId(String);           // validated; Display, FromStr, AsRef<str>, Serialize
                                    // accepts "132539691", "4031483-2", d-nb.info URIs
                                    // GndId::uri() -> "https://d-nb.info/gnd/{id}"

pub struct Link {
    pub id: GndId,
    pub label: Option<String>,      // from lobid; None from DNB
}

#[non_exhaustive]
pub struct Record {
    pub id: GndId,                  // canonical (after following merges)
    pub deprecated_ids: Vec<GndId>, // IDs merged into this record
    pub types: Vec<EntityType>,     // most specific first (we sort; sources don't)
    pub preferred_name: String,
    pub variant_names: Vec<String>,
    pub same_as: Vec<ExternalLink>,
    pub wikipedia: Vec<String>,
    pub homepage: Vec<String>,
    pub geographic_area_codes: Vec<String>, // raw codes, e.g. "XA-DE"
    pub subject_categories: Vec<SubjectCategory>,
    pub biographical_info: Vec<String>,
    pub meta: RecordMeta,           // created, modified, description level, license
    pub source: Backend,
    pub entity: Entity,
}

#[non_exhaustive]
pub enum Entity {
    Person(Person),
    NamePlaceholder(NamePlaceholder),
    Family(Family),
    CorporateBody(CorporateBody),
    ConferenceOrEvent(ConferenceOrEvent),
    Place(Place),
    Work(Work),
    SubjectHeading(SubjectHeading),
}
```

`Person`: `kind: PersonKind`, `forename/surname`, `gender: Vec<Gender>`,
`date_of_birth`, `date_of_death`, `place_of_birth: Option<Link>`,
`place_of_death`, `places_of_activity: Vec<Link>`, `period_of_activity`,
`occupations: Vec<Link>`, `fields_of_study`, `affiliations`,
`academic_degrees: Vec<String>`, `relations: Vec<Relation>`.

`NamePlaceholder`: `forename/surname` only (plus everything common in `Record`).

Relations (agrelon + GND: `hasChild`, `hasSpouse`, `hasTeacher`, …) are one list
of `Relation { kind: RelationKind, target: Link }`, not one field per relation.

### 5.3 Enums (vocabularies)

All enums: `#[non_exhaustive]`, `Copy` where possible, `FromStr` + `Display`,
`fn iri(&self) -> &'static str`, `Serialize`/`Deserialize`.

| Enum | Source | Notes |
|---|---|---|
| `EntityType` | GND ontology classes (~50) | Full list; `category()` → `EntityCategory`; `specificity()` for sorting |
| `EntityCategory` | Top-level classes | Person, Family, CorporateBody, ConferenceOrEvent, Place, Work, SubjectHeading |
| `PersonKind` | Sub-classes of `DifferentiatedPerson` | See §2.2 |
| `Gender` | `gender#male/female/notKnown` | |
| `RelationKind` | agrelon + GND relation properties | Common ones; unknown relations are skipped |
| `DescriptionLevel` | `description-level#1..7` | Cataloguing level |
| `Authority` | `sameAs` targets (VIAF, Wikidata, ISNI, ORCID, LCNAF, BnF, …) | `ExternalLink { authority: Option<Authority>, url }` |

Not enums, deliberately:
- **Geographic area codes**: kept as raw code strings (`"XA-DE"`). No helpers
  for now.
- **Subject categories** (GND-Systematik, `gnd-sc#14.4`, several hundred
  notations): a newtype `SubjectCategory { notation: String, label: Option<String> }`.
  A "common ones + fallback" enum was considered and rejected: there is no
  small set that dominates, the numbering is hierarchical (prefix matching on
  the notation is more useful than variants), and the enum would only rename
  strings. That would be window dressing.

**Unknown values** for `EntityType`, `RelationKind`, `Authority` (vocabularies
change over time) are skipped, never fatal. A record whose types are *all*
unknown fails with `Error::Parse`.

### 5.4 Dates

GND dates are heterogeneous: `"1974"`, `"1974-05-12"`, `"12.05.1974"`, `"-0384"`,
`"ca. 1500"`, `"19. Jh."`, ranges in `periodOfActivity` (`"1980-2000"`).

```rust
pub enum GndDate {
    Year(i32),
    YearMonth(i32, u8),
    Date(i32, u8, u8),
    Text(String),   // anything not reliably parseable; never lost
}
pub struct Period { pub start: Option<GndDate>, pub end: Option<GndDate>, pub raw: String }
```

A `chrono` feature with conversions can be added if needed.

### 5.5 Error

```rust
#[non_exhaustive]
pub enum Error {
    InvalidId(String),
    NotFound(GndId),
    Unsupported(&'static str),  // e.g. search on DNB backend
    Http(reqwest::Error),
    Status(reqwest::StatusCode),
    TooManyRedirects(GndId),
    Json(serde_json::Error),
    #[cfg(feature = "dnb")]
    Rdf(String),
    Parse(String),              // record violated an invariant
}
```

---

## 6. Phases

1. **Skeleton**: convert to a library (`lib.rs`, remove `main.rs`),
   `#![forbid(unsafe_code)]`, `Error`, `GndId` (+ tests).
2. **Model + lobid parser**: DTOs, `Record`, `Entity`, `Person`,
   `NamePlaceholder`, enums, `GndDate`. Fixture tests per category.
3. **Client**: `Client`, builder, `Backend` (lobid only), `get`, `resolve`,
   redirect policy, merged-ID handling, wiremock tests.
4. **Remaining entity types**: corporate body, place (incl. coordinates),
   work, subject heading, event, family.
5. **Search**: `SearchRequest` builder (`q`, `filter`, `from`, `size`,
   entity type), `SearchResult`; optional `Stream` of all pages.
6. **DNB backend** (feature `dnb`): Turtle parsing with `oxttl`, `Backend::Dnb`,
   fallback. Fixtures for an individualised person, a name placeholder, and a
   merged record must give identical `Record`s (except labels/source) on both
   backends.
7. **Optional**: bulk dump reader, `blocking` feature, `chrono` feature.
8. **Release**: README, doc examples (`cargo test --doc`), `0.1.0`.

The `Backend` enum and `record.source` exist from phase 3, so adding DNB in
phase 6 is non-breaking.

---

## 7. Testing

- Unit tests for `GndId`, `GndDate`, `IdStatus`, every enum's `FromStr`/`Display`.
- Fixture tests: real records in `tests/fixtures/` for each entity category,
  plus: name placeholder (`151594996`, DNB only), merged record
  (`1186749938` with deprecated `1188347497`), unknown type IRI, missing
  optional fields.
- Client tests with `wiremock` via configurable base URLs: 200, 301 (merge),
  301 chain, 301 to a foreign host (must be refused), 404, lobid 500 with and
  without fallback.
- No network in the default test run. Optional live tests behind `#[ignore]`.

---

## 8. Open questions

- Deleted (not merged) records: what do DNB and lobid return (404? 410?)?
  Find an example while implementing phase 3.
- Report lobid's 500-for-unknown-ID to hbz? If fixed to 404, the fallback logic
  can treat 404 only.
- Rate limits: set a descriptive default user agent; no known hard limits.
- Should `auth2wd` migrate to this crate? It would need the DNB backend (it
  relies on detecting name placeholders).
