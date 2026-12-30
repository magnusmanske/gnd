# gnd

Read-only Rust access to the [Gemeinsame Normdatei](https://d-nb.info/gnd/132539691)
(GND), the authority file maintained by the Deutsche Nationalbibliothek.

Records are identified by GND IDs such as `132539691`
(`https://d-nb.info/gnd/132539691`).

## Design

- **Typed domain model.** `Record`, `Entity`, `Person`, `Place`, … are always
  valid; raw JSON and RDF never leave the crate. Backend-specific DTOs are
  private and converted with `TryFrom`.
- **Pluggable backends.** [lobid-gnd](https://lobid.org/gnd) JSON is the
  default. The optional `dnb` feature adds direct DNB Turtle access. Both
  produce the same domain types.
- **Merged IDs.** `get` follows same-host redirects (at most three) and returns
  the canonical record with `deprecated_ids`; `resolve` reports the merge
  without downloading or parsing the record.
- **Parse, don't validate.** Once a `Record` exists, its invariants hold.
  Unknown vocabulary values are skipped; unknown entity types make parsing
  fail.
- **Offline parsing.** `Record::from_lobid_json` and
  `Record::from_dnb_turtle` use exactly the same code paths as the client, so
  fixtures and bulk dumps behave identically.
- **Safe and async.** No `unsafe` code (forbidden by lint configuration), no
  global state, typed IDs and one `thiserror` error enum.
- **Throttling-aware.** `429` and transient gateway errors are retried with
  exponential backoff and configurable limits; `Retry-After` is honoured.
  Optional per-host pacing is shared across client clones.
- **Localized names.** `variant_names` are `LocalizedName` values with optional
  BCP 47 language tags and a `matches_language` helper.

## Usage

```rust
use gnd::{Client, Entity, EntityType};

let client = Client::new()?;

let id: gnd::GndId = "132539691".parse()?;
let record = client.get(&id).await?;

match &record.entity {
    Entity::Person(person) => println!("{:?} {:?}", person.date_of_birth, person.gender),
    Entity::NamePlaceholder(placeholder) => println!("placeholder: {}", placeholder.name),
    _ => {}
}

let status = client.resolve(&"1188347497".parse()?).await?;

let hits = client
    .search("Manske")
    .entity_type(EntityType::DifferentiatedPerson)
    .size(20)
    .send()
    .await?;
```

`Client` is cheap to clone. Use `Client::builder()` to configure the backend,
a fallback, base URLs (tests/mirrors), a user agent or an existing
`reqwest::Client`.

## Backends

```rust
use gnd::{Backend, Client};

let client = Client::builder()
    .backend(Backend::Dnb)          // direct DNB Turtle
    .fallback(Backend::Lobid)       // lobid if DNB answers 404/500
    .base_url(Backend::Dnb, "http://127.0.0.1:1234")
    .user_agent("my-tool/1.0")
    .build()?;
```

- With the `dnb` feature, `Backend::Dnb` is available. Without it, lobid is the
  only backend.
- A fallback is retried on `404` and `500`. This makes name placeholders
  available (lobid does not serve them) while keeping lobid's labels elsewhere.
- **lobid reports unknown IDs as HTTP 500**, not 404. With a fallback this is
  resolved; without one, `get` returns `Error::Status(500)` and `resolve`
  returns `IdStatus::NotFound`.
- Search is lobid-only. A DNB-only client returns `Error::Unsupported`.
- DNB linked entities have no labels (`Link::label` is `None`).

## Throttling and retries

Requests are retried automatically on `429 Too Many Requests`, `408`, `502`,
`503` and `504` with exponential backoff (500 ms initially, doubling, capped at
30 s by default). A `Retry-After` header (delta-seconds or HTTP date) is
honoured when it requests a longer wait.

```rust
use std::time::Duration;
use gnd::Client;

let client = Client::builder()
    .max_retries(5)                          // default 3; 0 disables retries
    .retry_delay(Duration::from_secs(1))     // initial backoff, default 500 ms
    .max_retry_delay(Duration::from_secs(60)) // per-retry cap, default 30 s
    .min_request_interval(Duration::from_millis(200)) // optional host pacing
    .build()?;
```

HTTP `500` is retried for DNB but not for lobid, which uses it for unknown
IDs. Retries happen before any backend fallback is considered. Proactive
per-host pacing is disabled by default; its state is shared across clones of a
`Client`.

## Merged IDs

```rust
use gnd::IdStatus;

let old: gnd::GndId = "1188347497".parse()?;

match client.resolve(&old).await? {
    IdStatus::Current => {}
    IdStatus::Merged { into } => println!("merged into {into}"),
    IdStatus::NotFound => {}
}

let record = client.get(&old).await?;
assert!(record.was_merged_from(&old));
```

## Dates

GND dates are heterogeneous. `GndDate` models full dates, year-month, year and
an unparsed `Text` fallback that preserves the original string. `Period` keeps
the raw range plus parsed start and end when possible.

## Feature flags

| Feature | Effect |
|---|---|
| `dnb` | Adds `Backend::Dnb` (Turtle via `oxttl`/`oxrdf`) and `Record::from_dnb_turtle` |

## Testing

```sh
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --check
```

The default test suite uses fixtures and `wiremock`; it performs no network
access. Fixtures cover individualised persons, name placeholders, all entity
categories and merged records.
