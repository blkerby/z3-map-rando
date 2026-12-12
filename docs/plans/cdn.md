# CDN for static assets

Serve the content-hashed files under `/_app/immutable/` through a Bunny.net pull zone, while pages and the API stay on the randomizer server. The pull zone fetches from the server, so deployment still ships one Docker image with no upload step. The server already sends `Cache-Control: public, max-age=31536000, immutable` on those files, which lets the CDN keep them.

## Frontend

- Set SvelteKit's `kit.paths.assets` from an optional build-time environment variable holding the CDN's absolute URL, such as `https://cdn.example.com`. Without it, local Docker builds and the dev server keep serving assets from the server. The production Docker build passes it as a build argument.
- Add `<link rel="preconnect">` to the CDN host so the extra connection starts early.

## Server

- Send `Cache-Control: no-cache` on `/_app/version.json`. SvelteKit fetches it from `${paths.assets}/_app/version.json`, so it passes through the CDN. If the CDN cached it, client-side navigation and `rethrowAssetError` (`src/lib/api.ts`) would not notice a new version after a deploy, and would show errors instead of reloading or asking the player to reload.
- Files from `frontend/static/` (such as `robots.txt`) are also referenced through `paths.assets`; confirm they are cacheable or exclude them.
- Add `Access-Control-Allow-Origin` on `/_app/` responses, or enable Bunny's CORS headers for the `js`, `css`, `woff`, `woff2`, `wasm`, and `bin` extensions. Module scripts, fonts, and `fetch` of the Wasm module and catalogs from another origin all require it.

## Bunny configuration

- Point the pull zone's origin at the randomizer server and set it to respect origin cache headers.
- Check that a cached old asset survives a deploy at edges that already hold it. This narrows, but does not close, the window in which a page loaded before a deploy requests assets the new server no longer has.

## Alternatives considered

- Putting the whole site behind the pull zone adds edge TLS termination for pages and shields the server, but requires excluding `/api/` from caching, raising the origin response timeout to cover queued generation, and reading client IPs from `X-Forwarded-For`. HTML is `no-cache`, so the CDN would not save its transfer.
- Hosting the build in Bunny Storage with an API-only server keeps every old asset available, but splits each release into an upload and a server deploy that must be ordered, and moves the seed-page SPA fallback, directory index files, trailing-slash redirects, and `/api/` routing into Bunny rules or a separate API host with CORS.
