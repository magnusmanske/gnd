
# Hard rules
- **Do not mention AI agents in commit messages.**
- **`git commit` is pre-authorized; `git push` is not.** Use sensible commit groupings for larger changes.
- ** Keep security in mind**, especially if this is a web-facing product.
- Always keep **code readability and long-term maintenance** in mind. Humans work on this code as well, so keep code and comments succinct and clear.
- **Keep the code simple** and elegant.
- **Aim to keep code small** where possible.
- Adhere to **SOLID and DRY principles**.
- Use **best practices** and **language standards**.
- **Take advantage of the Rust language**. "Parse, don't validate" etc.
- **No unsafe code**. Only use safe Rust.
- **Write code that does not panic**. Avoid panics in production code. Return proper `Result` errors instead.
- Prefer a **parse, don't validate** approach. A `struct` should always be valid, ideally.
- **Write tests** where it makes sense. Aim to keep test coverage high and tests simple.
- **Warn me if you think what I ask of you is a bad idea.** Or just window dressing, with no improvement of functionality, UX, or code readability. Be honest.
- **Fix clippy warnings**, even pre-existing ones.

# Project intentions
See `PLAN.md` for the full design. In short:
- `gnd` is a **read-only Rust library** for GND authority data from the DNB (e.g. `https://d-nb.info/gnd/132539691`).
- **Pluggable backends**, selectable by the end user via `ClientBuilder::backend(..)` / `.fallback(..)`: **lobid-gnd JSON** (`https://lobid.org/gnd/{id}.json`) is the default and first implementation; **direct DNB access** (Turtle, feature `dnb`) follows later. Both produce the same domain types. Design every API so adding DNB is non-breaking.
- Expose **bespoke, always-valid domain types** (`Record`, `Entity`, `Person`, …), built from private per-backend DTOs via `TryFrom`. Never expose raw JSON/RDF.
- **Individualised persons and name placeholders** (`DifferentiatedPerson` vs `UndifferentiatedPerson`) are separate `Entity` variants. Note: lobid does not serve name placeholders (returns 500); only DNB does.
- **Merged IDs**: both sources answer with `301` to the new ID. `get` follows (same host only, bounded), `Record` lists `deprecated_ids`, `resolve` reports `IdStatus` without fetching the record.
- Encode common GND constants (entity types, person kinds, gender, relations, description level, external authorities) as **`#[non_exhaustive]` enums**. Geographic area codes stay raw strings; subject categories are a newtype, not an enum.
- Interface: async `Client` with a builder (configurable base URLs for tests/mirrors), typed `GndId`, one `thiserror` `Error` enum. No `anyhow`, no global state.
- Parsing is decoupled from fetching, so fixtures and bulk dumps use the same code path.
- Tests use fixtures and `wiremock`; no network access in the default test run.
