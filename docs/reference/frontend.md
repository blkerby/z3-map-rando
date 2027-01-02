# ALTTP Map Randomizer frontend

Web UI for the randomizer (SvelteKit + Svelte 5 + Bootstrap), built as static files with `adapter-static`.

## Develop

From the repository root:

```sh
npm install
npm run dev                         # then open the URL printed by Vite
npm run dev -- --store file:seeds   # arguments after -- go to the randomizer server
```

`npm run dev` runs Vite with hot reload together with the randomizer server, which serves only the API; Vite forwards `/api/` requests to it. When other files in the repository change, `scripts/dev.js` runs Bazel, which rebuilds what depends on them, and restarts the API if needed. Pages show a toast during the rebuild and reload once if the server restarted or the browser package changed. After a restart, Vite waits for the API to answer with the new [build ID](backend.md#build-id) before reloading pages. Inside `frontend/`, `npm run check` type-checks. Node is needed to develop and build the frontend, but not to serve the built site.

[`scripts/prepare.js`](../../frontend/scripts/prepare.js) builds the catalogs, settings data, project version and browser package with Bazel, and copies them from `bazel-bin`, leaving files with unchanged contents alone. `npm run build` makes optimized builds and copies them into `build/`. Everything else makes development builds, in `build/dev/`, so an optimized build doesn't affect a running development session. `npm run dev` and `npm run build` also build the server. Loading the Vite configuration in any other way, such as with `npm run check` or an editor's Svelte support, prepares the same development files without the server.

The browser package is `crates/browser` compiled to WebAssembly, with its JavaScript interface. Bazel provides the Rust target, `wasm-bindgen` and, for optimized builds, `wasm-opt`. Compiling its C code requires Clang. Save ROM uses that package to patch the player's ROM in the browser with the seed from `/api/seed/<name>`, its filtered catalog from `/api/seed/<name>/retiling`, and the patch catalog bundled by Vite. A [custom Link sprite](link_sprites.md#website) comes from its own file, either one of the static assets or the player's.

## Serve the built site

From the repository root:

```sh
npm run build
build/z3-map-rando-server
```

Open `http://127.0.0.1:8080/`. The server reads `frontend/build/` from disk, so after rebuilding only the frontend, refresh the browser to see the new build. After changes to the server or catalogs, restart it. Pages use trailing slashes and are emitted as directory indexes, such as `generate/index.html`; `/generate` redirects to `/generate/`. Seed pages (`/seed/<name>/`) are not prerendered; the server answers them with the `spa.html` fallback.

Use `VITE_DEV_SITE=true npm run build` to build the development preview with a home page notice and `noindex` metadata on every page. CI sets it for `main`. Release tags and local builds default to the stable site.

Set `ASSETS_URL` (for example, `ASSETS_URL=https://z3-map-rando.b-cdn.net npm run build`) to serve `/_app/` assets through a CDN pull zone and emit a `<link rel="preconnect" crossorigin>` tag for it. Local builds leave `ASSETS_URL` empty and serve assets from the randomizer server. CI sets it to `https://z3-map-rando-dev.b-cdn.net` for `main` and `https://z3-map-rando.b-cdn.net` for releases.

The server accepts `--bind` and `--static-dir` (relative to the current working directory). For example, to serve a deployed build using the compiled binary:

```sh
z3-map-rando-server --bind 0.0.0.0:8080 --static-dir /path/to/frontend/build
```

The [`Dockerfile`](../../Dockerfile) only packages the output of `npm run build` and the map pool, so run `npm run build` before `docker build`. The image must have the same or a newer glibc than the machine that built the server, so an image built on a newer system than the Dockerfile's Ubuntu version may not run. CI builds on the same version.

See [the backend setup](backend.md) for catalogs and seed storage configuration.

## Settings

The settings data (built-in presets, skill difficulties, items) comes from `settings_data.json`, which Bazel builds from the `data/` directory (the `$settings_data` alias). See [`docs/reference/data-formats`](data-formats/) for the settings document format.

The Generate page is written directly as Svelte components (`src/lib/generation/GenerationSettings.svelte`, `src/lib/customization/CustomizationSettings.svelte`). Each setting component names its path in the settings (e.g. `['skill', 'tech', '5']`) and registers its label with the settings store while mounted, which is how the summary panel and search know about it. The store (`src/lib/settings/store.svelte.ts`) handles presets, tweaks, and unsaved changes by path.

## Logic pages

The Logic pages (`/logic/`) show the [`z3-json-data`](../../z3-json-data/) logic: an index of rooms by type, a page per room (`/logic/<room_id>/`), and a page per strat (`/logic/<room_id>/<strat_id>/`, using the strat's stable `id`). They are prerendered from the room files at build time by `src/lib/server/logic.ts` (through the `$z3_json_data` alias), with each strat's difficulty from `logic_data.json`: the first built-in skill preset, easiest first, that the strat passes with (or Ignored). A strat passes when, with every item and progress flag owned, one of its compiled edges succeeds from unused resources with any follower possible, for some combination of cleared room obstacles (`crates/generator/src/strat_check.rs`). Requirements and other strat properties are shown as their source JSON text, sliced from the room file so they keep its formatting. Diagrams come from the `roomDiagrams` folders (`src/lib/logic/diagrams.ts`): overworld rooms by file prefix, dungeons by name and floor, one floor at a time. Dev notes are hidden unless enabled with a toggle, remembered in the browser. A room page can list only the strats passing with a difficulty: a built-in skill preset, or a built-in or saved root preset that tweaks its skill preset (one without skill tweaks would repeat a listed option). The check runs in the browser through the `browser` WebAssembly package (`src/lib/logic/difficulty.ts`). A saved preset stored under another [build ID](backend.md#build-id) is processed on the server when chosen, saved back, and what processing changed is shown. The choice is remembered in the browser.

## ROM

You need your own copy of the game. The file stays in the browser (IndexedDB) and is never uploaded. ROMs are git-ignored; do not commit them.
