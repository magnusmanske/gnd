#![forbid(unsafe_code)]
//! Read-only access to the [Gemeinsame Normdatei][gnd] (GND).
//!
//! The default backend is [lobid-gnd][lobid], which serves compact JSON-LD.
//! With the `dnb` feature, records can also be fetched directly from the DNB
//! as Turtle. Both backends produce the same always-valid domain types.
//!
//! Throttling (`429 Too Many Requests`) and transient gateway errors are
//! retried with exponential backoff. `ClientBuilder` configures the retry
//! count and delays; `Retry-After` is honoured.
//!
//! [gnd]: https://d-nb.info/gnd/132539691
//! [lobid]: https://lobid.org/gnd
//!
//! # Example
//!
//! ```no_run
//! use gnd::{Client, Entity};
//!
//! # async fn run() -> Result<(), gnd::Error> {
//! let client = Client::new()?;
//! let id: gnd::GndId = "132539691".parse()?;
//! let record = client.get(&id).await?;
//!
//! match &record.entity {
//!     Entity::Person(person) => println!("{:?} {:?}", person.date_of_birth, person.gender),
//!     Entity::NamePlaceholder(placeholder) => println!("placeholder: {}", placeholder.name),
//!     _ => {}
//! }
//! # Ok(())
//! # }
//! ```
//!
//! Offline data can be parsed with the same code path:
//!
//! ```
//! # fn run() -> Result<(), gnd::Error> {
//! let json = r#"{
//!   "id": "https://d-nb.info/gnd/132539691",
//!   "gndIdentifier": "132539691",
//!   "preferredName": "Manske, Magnus",
//!   "type": ["DifferentiatedPerson"]
//! }"#;
//! let record = gnd::Record::from_lobid_json(json)?;
//! assert_eq!(record.id.as_str(), "132539691");
//! # Ok(())
//! # }
//! ```

mod backend;
mod client;
mod date;
mod error;
mod id;
mod model;
mod vocab;

pub use client::{Backend, Client, ClientBuilder, SearchRequest, SearchResult};
pub use date::{GndDate, Period};
pub use error::Error;
pub use id::{GndId, IdStatus};
pub use model::{
    ConferenceOrEvent, Coordinates, CorporateBody, Entity, ExternalLink, Family, Link,
    LocalizedName, NamePlaceholder, Person, Place, Record, RecordMeta, Relation, SubjectCategory,
    SubjectHeading, Work,
};
pub use vocab::{
    Authority, DescriptionLevel, EntityCategory, EntityType, Gender, PersonKind, RelationKind,
};
