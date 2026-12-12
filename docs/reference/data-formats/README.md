# Data formats

Status: draft. This directory defines the data formats that are persisted or exchanged by the randomizer. Most of them carry a commitment to indefinite backward compatibility: data written by any deployment, including dev-site builds, must remain usable by every later deployment. Therefore, these formats deserve special attention, and so are designed and documented separately from the implementation plans in [`docs/plans/`](../../plans/).

## Documents

| Document | Covers | Stability |
| --- | --- | --- |
| [settings-data.md](settings-data.md) | Shared build-time data, source ownership, scopes, preset files, frontend-owned presentation | Internal build inputs |
| [settings.md](settings.md) | Scoped live and pinned settings, setting identifiers, preset resolution, vocabulary rules, migration and normalization, lenient loading, customization presets | Permanent |
| [schemas.md](schemas.md) | Settings schemas and validation | Internal build inputs |
| [seed-data.md](seed-data.md) | Seed record, pinned settings document, resolved values, generation results, spoiler, captured ruleset, seed IDs, re-patching | Permanent |
| `autotracker.md` (not yet written) | Memory contract exposed to autotrackers | Permanent |
| [backend-api.md](backend-api.md) | Generation requests, upgrade notices, seed inspection, and runtime response wrappers | No stability commitment |

SRAM layout is internal and may change freely, so it is not covered here.

## Common principles

- **Migration is by shape, not by version.** Persisted data is migrated by recognizing older shapes, and compatible changes, such as optional fields whose absence keeps the old meaning, need no migration. Settings documents and seed records record the randomizer version that wrote them, so that a version-based migration remains possible if a change ever cannot be recognized by shape; no migration consults it yet.
- **Migrations preserve behavior as closely as possible.** Structural and semantic migration bring persisted settings into the current settings representation. Updating inherited values to current built-in presets and defaults is a separate operation applied only to live settings. A seed's migrated resolved values are authoritative; its pinned settings document is not re-resolved. The frontend displays migrated seed data with current Svelte components and bundled display data; historical UI descriptions are not retained or required.
