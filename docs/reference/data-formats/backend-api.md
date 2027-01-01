# Randomizer backend API

Status: draft. This document describes the planned HTTP endpoints and their request/response wrappers. Exact endpoint names and wrapper fields remain open.

## Stability

There is no stability commitment for this API. Its main consumer is the frontend, which is deployed together with the backend, so endpoints and wrapper fields may change in any release. Persisted [settings documents](settings.md) and [seed records](seed-data.md) keep their own compatibility rules. Supporting old saved data does not require maintaining every historical frontend/API pairing.

## Endpoints

- **Generation:** generate a seed from a [settings document](settings.md), migrating and updating live settings before generation.
- **Settings processing:** migrate and recover one stored or imported settings document for loading in the editor.
- **Seed data:** return a generated seed with its resolved values and pinned settings document migrated to the current representation; the stored record remains unchanged.
- **Logic data:** supply runtime logic features as needed. The settings editor does not depend on this endpoint to obtain technique, notable, proficiency, or preset data.

The frontend bundles [shared settings data](settings-data.md) at build time. There is no settings-catalog endpoint or runtime catalog-fetch/cache protocol.

## Generation

The current implementation is `POST /api/generate` with request `{"settings": <settings document>}`. It returns HTTP 201 with `{"seed": "<seed name>", "notices": []}` after saving the seed. Additional requests queue while one generation request is active. `GET /api/seed/{name}` returns the saved seed, migrated by `SeedData::read`. See [backend setup](../backend.md) for storage and runtime configuration.

The backend and CLI use `seed_data::SettingsContext::process_generation_settings` for live documents. The endpoint and CLI default to strict mode; the CLI supports opt-in recovery with `--recover-settings`. The shared report retains structured paths, messages, and replacement values; the HTTP response and CLI currently render notices as strings. A blocking settings-processing error returns HTTP 422 with an `error` string and an `errors` array containing all collected structured findings. The shared report checks the item-pool total after optional starting-equipment deduction, and the generator independently rejects a total exceeding its ordinary locations; that check also returns HTTP 422.

A generation request consists mainly of a scoped settings document, including its preset selections and tweaks. It preserves inheritance rather than turning every resolved value into an explicit tweak.

The backend uses the ordinary live-settings path: migrate while preserving meaning, adopt current built-in presets/defaults for inherited values, validate strictly without recovery, then generate. This also handles requests from an outdated frontend.

The authoritative settings actually used are available through the resulting seed's data endpoint. It also supplies migration/update notices where applicable. For example, the frontend may report: "Your settings were from an older version and were updated." The exact response fields remain open.

The user can inspect those settings through the normal generated-seed view. An outdated client does not need a separate preview or version-negotiation workflow before generation. If a frontend is too old to display the returned representation, ordinary refresh/recovery handling can apply; optimizing this uncommon case is not a design priority.

## Settings processing

`POST /api/settings/process` processes one generation or customization document in recovery mode and returns the cleaned document with its notices and remaining cross-setting errors, or reports it as unrecoverable. The frontend uses it for stored documents saved under another [build ID](../backend.md#build-id) and for imports. As with every API request, the server rejects one from a page of another build, which then reloads, since its bundled data may not describe the cleaned document ([build ID](../backend.md#build-id)). See [backend setup](../backend.md#settings-processing) for the request and response.

## Seed inspection

Newly generated and historical seeds use the same inspection path. The backend migrates the resolved values and pinned settings document to the current representation while preserving their behavior; it does not apply live preset/default updates.

The frontend presents that result with its Svelte components and bundled display data. The returned resolved values are authoritative, including when the seed was just generated from an older frontend. The frontend uses its bundled built-ins only as the baseline that the values' tweaks are shown against (see [seed data](seed-data.md#settings)), never to reconstruct the values.
