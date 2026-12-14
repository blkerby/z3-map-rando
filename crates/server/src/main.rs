use actix_files::{Files, NamedFile};
use actix_web::dev::Service;
use actix_web::http::header;
use actix_web::middleware::{Compress, Logger};
use actix_web::{App, HttpResponse, HttpServer, web};
use anyhow::{Context, Result};
use clap::Parser;
use generate::GenerationState;
use generator::metadata::compute_catalog_hash;
use serde_json::json;
use server::store::Store;
use std::{fs, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

mod generate;
mod settings;

#[derive(Parser)]
#[command(name = "z3-map-rando-server", about = "Serve the randomizer website")]
struct Args {
    /// Address and port to listen on.
    #[arg(long, default_value = "127.0.0.1:8080")]
    bind: SocketAddr,
    /// Seconds after acquiring the slot during which a generation attempt may start.
    #[arg(long, default_value_t = 10)]
    generation_timeout_seconds: u32,
    /// Directory containing the built frontend.
    #[arg(long, default_value = "frontend/build")]
    static_dir: PathBuf,
    /// Object store: mem, file:<directory>, or s3://<bucket>/<prefix>.
    #[arg(long, default_value = "mem")]
    store: String,
    /// Check whether a seed key exists before uploading instead of using an atomic create-only write.
    #[arg(long)]
    store_check_before_put: bool,
    /// Serve only the API, not the built frontend (for the Vite dev server, which serves the pages).
    #[arg(long)]
    api_only: bool,
}

#[actix_web::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp_millis()
        .init();
    if !args.api_only {
        std::fs::metadata(args.static_dir.join("index.html")).with_context(|| {
            format!(
                "reading {}/index.html; run npm run build in frontend/ first",
                args.static_dir.display()
            )
        })?;
    }

    let config_path = std::path::Path::new("catalog-build.toml");
    let config: toml::Table = if config_path.exists() {
        toml::from_str(&fs::read_to_string(config_path)?)?
    } else {
        toml::Table::new()
    };
    let catalog_dir = PathBuf::from(
        config
            .get("output_directory")
            .and_then(toml::Value::as_str)
            .unwrap_or("build"),
    );
    let map_pool_path = PathBuf::from(
        config
            .get("map_pool")
            .and_then(toml::Value::as_str)
            .unwrap_or("maps/map_pool.bin"),
    );
    let logic_bytes = fs::read(catalog_dir.join("logic_catalog.bin"))
        .context("reading logic catalog; run catalog_builder first")?;
    let retiling_bytes = fs::read(catalog_dir.join("retiling_catalog.bin"))
        .context("reading retiling catalog; run catalog_builder first")?;
    let patches =
        patch_catalog::decode_catalog(fs::File::open(catalog_dir.join("patch_catalog.bin"))?)
            .context("decoding patch catalog")?;
    // Identifies this backend build to pages, which compare it with their own (see docs/reference/backend.md).
    let build_id = header::HeaderValue::from_str(
        fs::read_to_string(catalog_dir.join("build-id"))
            .context("reading build ID; run npm run build first")?
            .trim(),
    )?;
    let state = web::Data::new(GenerationState {
        version: fs::read_to_string(catalog_dir.join("version.txt"))
            .context("reading version; run catalog_builder first")?,
        logic: logic_catalog::decode_catalog(logic_bytes.as_slice())?,
        presets: preset_catalog::decode_catalog(fs::File::open(
            catalog_dir.join("preset_catalog.bin"),
        )?)?,
        map_pool: fs::read(&map_pool_path)
            .with_context(|| format!("reading map pool {}", map_pool_path.display()))?,
        logic_hash: compute_catalog_hash(&logic_bytes),
        retiling: retiling_catalog::decode_catalog(retiling_bytes.as_slice())?,
        patches,
        retiling_hash: compute_catalog_hash(&retiling_bytes),
        store: Store::open_store(&args.store, args.store_check_before_put)?,
        slot: Arc::new(Semaphore::new(1)),
        timeout: Duration::from_secs(args.generation_timeout_seconds.into()),
    });

    let static_dir = args.static_dir.clone();
    let api_only = args.api_only;
    let server = HttpServer::new(move || {
        App::new()
            // API requests from a page of another build, which sends its own ID, fail before taking effect so
            // the page can reload. Requests without an ID, e.g. from other tools, pass.
            .wrap_fn({
                let build_id = build_id.clone();
                move |req, srv| {
                    let stale = req.path().starts_with("/api/")
                        && req
                            .headers()
                            .get("x-build-id")
                            .is_some_and(|id| *id != build_id);
                    let call = if stale { Err(req) } else { Ok(srv.call(req)) };
                    async move {
                        match call {
                            Ok(call) => Ok(call.await?.map_into_left_body()),
                            Err(req) => Ok(req
                                .into_response(HttpResponse::Conflict().json(json!({
                                    "error": "The randomizer has been updated. Reload the page to continue."
                                })))
                                .map_into_right_body()),
                        }
                    }
                }
            })
            .wrap(Logger::default())
            .wrap(Compress::default())
            // Every response carries the build ID. Pages and `/_app/version.json` are revalidated on every
            // load so a deploy reaches browsers at once: a page cached from before it would run other
            // settings data than the server. Files under `/_app/immutable/` have content hashes in their
            // names, so browsers and the CDN may keep them without revalidating. Responses under `/_app/`
            // allow cross-origin reads so a CDN pull zone can serve module scripts, fonts, Wasm, catalogs,
            // and version checks to the site.
            .wrap_fn({
                let build_id = build_id.clone();
                move |req, srv| {
                    let path = req.path();
                    let is_app_asset = path.starts_with("/_app/");
                    let is_immutable = path.starts_with("/_app/immutable/");
                    let is_version = path == "/_app/version.json";
                    let response = srv.call(req);
                    let build_id = build_id.clone();
                    async move {
                        let mut response = response.await?;
                        let is_success = response.status().is_success();
                        let headers = response.headers_mut();
                        headers.insert(header::HeaderName::from_static("x-build-id"), build_id);
                        if is_app_asset {
                            headers.insert(
                                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                                header::HeaderValue::from_static("*"),
                            );
                        }
                        let is_html = headers
                            .get(header::CONTENT_TYPE)
                            .is_some_and(|value| value.as_bytes().starts_with(b"text/html"));
                        if is_html || is_version {
                            headers.insert(
                                header::CACHE_CONTROL,
                                header::HeaderValue::from_static("no-cache"),
                            );
                        } else if is_immutable && is_success {
                            headers.insert(
                                header::CACHE_CONTROL,
                                header::HeaderValue::from_static(
                                    "public, max-age=31536000, immutable",
                                ),
                            );
                        }
                        Ok(response)
                    }
                }
            })
            .app_data(state.clone())
            .route("/api/generate", web::post().to(generate::generate_seed))
            .route(
                "/api/settings/process",
                web::post().to(settings::process_settings),
            )
            .route("/api/seed/{name}", web::get().to(generate::get_seed))
            .route(
                "/api/seed/{name}/retiling",
                web::get().to(generate::get_seed_retiling),
            )
            .configure(|config| {
                if api_only {
                    return;
                }
                config
                    .route(
                        "/seed/{name}/",
                        web::get().to({
                            // Seed pages aren't prerendered; the frontend's SPA fallback renders them.
                            let fallback = static_dir.join("spa.html");
                            move || NamedFile::open_async(fallback.clone())
                        }),
                    )
                    .service(
                        Files::new("/", &static_dir)
                            .index_file("index.html")
                            .redirect_to_slash_directory(),
                    );
            })
    })
    .bind(args.bind)?;

    if api_only {
        log::info!("Serving the API at http://{}", args.bind);
    } else {
        log::info!(
            "Serving {} at  http://{}",
            args.static_dir.display(),
            args.bind
        );
    }
    server.run().await?;
    Ok(())
}
