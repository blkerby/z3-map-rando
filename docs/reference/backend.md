# Randomizer backend

Run commands from the repository root. For development, `npm run dev` runs the server together with the frontend's development server (see [the frontend guide](frontend.md#develop)); arguments after `--` go to the server, e.g. `npm run dev -- --store mem`. To serve the built site at `http://127.0.0.1:8080/` instead:

```sh
npm run build
cargo run --release --package server -- --store mem
```

The server loads `logic_catalog.bin`, `retiling_catalog.bin`, `patch_catalog.bin`, and `preset_catalog.bin` from the `output_directory` in `catalog-build.toml` (default `build/`), and reads the configured `map_pool` (default `maps/map_pool.bin`), once at startup. Building the server updates the catalogs whenever their inputs change, using the same `catalog-build.toml` as the CLI.

## Seed storage

`--store` selects one shared store for all server workers:

| Value | Storage |
| --- | --- |
| `mem` | In memory, until the server exits; the default |
| `file:path/to/store` | Filesystem directory, created if needed; relative to the working directory |
| `s3://bucket/prefix` | S3-compatible bucket, with all objects under the optional prefix |

For S3, use the `object_store` library's AWS environment configuration: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, optional `AWS_SESSION_TOKEN`, `AWS_DEFAULT_REGION`, and a custom `AWS_ENDPOINT_URL_S3` for compatible services. HTTP endpoints require `AWS_ALLOW_HTTP=true`. The bucket must already exist. Storage errors never fall back to another backend.

Applications save and load whole objects using logical keys. The store compresses every saved object with Zstd level 3, appends `.zst` to its physical key, and decompresses when loading through the logical key. For example, `seeds/ABC123.json` is stored as `seeds/ABC123.json.zst`, or `prefix/seeds/ABC123.json.zst` inside the configured S3 bucket. Writes are atomic and create-only by default. Keep filesystem storage outside `frontend/build/`.

Pass `--store-check-before-put` for stores that lack conditional create-only PUTs, such as Backblaze B2. The server writes only when `HEAD` reports that the key is missing. This check and the write are separate operations, so concurrent writers targeting the same key can overwrite each other.

## Generation

`POST /api/generate` accepts a JSON object containing a scoped `settings` document. Settings retain built-in preset selections and sparse tweaks, rather than requiring resolved values. See [the settings format](data-formats/settings.md).

```json
{"settings":{"preset":"default","map_layout":"vanilla"}}
```

The backend processes settings strictly: it applies migrations, resolves current preset scopes, validates schema and semantic constraints, normalizes redundant tweaks, and calls the generator. Unknown keys, unknown presets, and invalid values return HTTP 422 with structured findings rather than being recovered. No vocabulary migrations are needed yet. Item pools after optional starting-equipment deduction may be smaller than the ordinary-location count; unused locations are empty. Oversized pools return HTTP 422 before allocating the item pool; generation and storage failures return HTTP 500.

Requests wait in acquisition order for one shared generation slot. The generation deadline defaults to 10 seconds from slot acquisition and can be set with `--generation-timeout-seconds <seconds>`. The generator checks the deadline before each seed attempt. If it has expired, the server returns HTTP 504. An attempt already in progress can finish after the deadline and still produce a seed. On success it holds the slot through the storage upload. The queue is process-local, and requests stay open while they wait. Queueing and storage time are outside the generation deadline. Deployment proxy timeouts must accommodate both as well as generation.

After successfully saving the seed, the server returns HTTP 201 with `{"seed":"<seed name>","notices":[]}`. No seed data is returned. Each saved seed contains its resolved generation settings, cleaned public settings document, metadata, and generation results.

## Settings processing

The browser calls the shared Rust processor on the server so it can load settings without downloading a WebAssembly build of the JSON Schema validator. If a request fails, the editor offers a retry and preserves the stored document. If the server reports an unreadable document, the editor lets the player copy it before discarding it. [Loading and recovery](data-formats/settings.md#lenient-loading)

`POST /api/settings/process` processes one stored or imported settings document in recovery mode, so the frontend can load it. The request names the settings context, `generation` or `customization`:

```json
{"kind":"generation","document":{"preset":"default","map_layout":"weird"}}
```

The response always has HTTP 200. A `status` of `processed` comes with the cleaned `document`, the `notices` describing what recovery changed, and the cross-setting `errors` left for the player to fix, such as an item pool larger than the available locations. A `status` of `unrecoverable` means recovery failed even without tweaks, which indicates a bug; it is logged, and the frontend can only offer to discard the document. Other HTTP errors are about the request or server, not the document.

## Build ID

`build/build-id` identifies the backend build to pages, which may not work with the data of another build. The browser also stores it with each settings document it saves, to know which ones need [processing](#settings-processing) again. Most backend builds change settings processing or its data, so a narrower identifier would save few requests. The server reads it at startup and sends it in an `X-Build-Id` header on every response, and the frontend bundles it. Pages send their ID in the same header on every API request. The server answers a request with another ID with HTTP 409 before handling it, so it takes no effect; requests without the header, such as from other tools, are handled normally.

On a 409 while loading, the page reloads once. On one from Generate or Save ROM, it reloads and repeats the action, showing that it was updated, unless loading after the reload produced notices or the settings have problems, which leaves the action to the player. Save ROM on a seed with modified settings, or a reload into the same build (such as a stale cached page), asks the player to reload instead. Unlocked settings edits on a seed page survive reloads in the browser tab. Saving again after the reload may be blocked by browsers that require a click to download.

The ID changes only with the backend, so that frontend-only changes do not cause mismatches. The Docker build writes one per image, the dev script writes a fresh one before each server start (see [the frontend guide](frontend.md#develop)), and `npm run build` writes one only if none exists. With `npm run build` and `cargo run`, the server serves new frontend builds without restarting, but after backend changes it must be restarted by hand; mismatches are not detected in this flow. Settings documents that the browser stored before the change are not [processed](#settings-processing) again either, unless `build/build-id` is deleted before `npm run build`.

## Caching and CORS

HTML responses and `/_app/version.json` are sent with `Cache-Control: no-cache` so browsers and any CDN pull zone revalidate them after a deploy. Successful responses under `/_app/immutable/` are sent with `Cache-Control: public, max-age=31536000, immutable`. All responses under `/_app/` include `Access-Control-Allow-Origin: *` so a CDN pull zone can serve module scripts, fonts, WebAssembly, catalogs, and version checks cross-origin to the site. In production and dev, Bunny.net pull zones point at the randomizer server as their origin, respect origin `Cache-Control` headers, and block requests outside `/_app/`.

## Seed retrieval

`GET /api/seed/<seed name>` returns the saved seed JSON, or HTTP 404 if no such seed exists. The frontend's seed link is `/seed/<seed name>/`; seeds are not known at build time, so the server answers that path with the frontend's SPA fallback page (`spa.html`), which loads the seed through the API.

`GET /api/seed/<seed name>/retiling` returns the binary retiling catalog for that seed. The server resolves static layers and dynamic tile dependencies from the current catalogs on request. Save ROM uses the result with the matching browser patcher and patch catalog. The CLI can use it when patching the same seed with `--seed` and `--retiling-catalog`.

The CLI uses the same processor in strict mode by default. Pass `--recover-settings` alongside `--settings path/to/settings.json` to remove unknown entries and restore invalid submitted entries from the selected baseline, with notices. Cross-setting failures remain blocking. It shares the seed metadata helpers, but reads and writes plain `.json` seeds. Compression belongs to object storage, independently of seed serialization.
