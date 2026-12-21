use actix_web::{HttpResponse, web};
use generator::{GenerationTimeout, inputs::InvalidSettings, metadata::create_metadata};
use logic_catalog::LogicCatalog;
use preset_catalog::PresetCatalog;
use rand::{SeedableRng, rngs::StdRng};
use seed_data::{SeedData, SettingsErrors, SettingsMode, SkillSettings};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use server::store::Store;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

pub struct GenerationState {
    /// Project version, from the catalog builder's `version.txt`.
    pub version: String,
    pub logic: LogicCatalog,
    pub presets: PresetCatalog,
    pub map_pool: Vec<u8>,
    pub retiling: retiling_catalog::RetilingCatalog,
    pub patches: patch_catalog::PatchCatalog,
    pub logic_hash: String,
    pub retiling_hash: String,
    pub store: Store,
    pub slot: std::sync::Arc<Semaphore>,
    pub timeout: Duration,
}

#[derive(Deserialize)]
pub struct GenerateRequest {
    pub settings: Value,
}

#[derive(Serialize)]
struct GenerateResponse {
    seed: String,
    notices: Vec<String>,
}

pub async fn generate_seed(
    state: web::Data<GenerationState>,
    request: web::Json<GenerateRequest>,
) -> HttpResponse {
    // Wait without occupying an HTTP or blocking-pool worker; all Actix workers share this slot.
    let permit = state.slot.clone().acquire_owned().await.unwrap();
    let deadline = Instant::now() + state.timeout;
    let request = request.into_inner();
    let worker_state = state.clone();
    let result = web::block(move || -> anyhow::Result<_> {
        // A started blocking task keeps the slot even if its HTTP handler is dropped.
        let permit = permit;
        let report = worker_state.presets.process_generation_settings(
            &request.settings,
            SettingsMode::Strict,
            &worker_state.version,
        )?;
        let mut notices = Vec::new();
        for notice in &report.notices {
            notices.push(notice.to_string());
        }
        let settings = report.finish_processing()?;
        let numeric_seed = rand::random();
        let metadata = create_metadata(
            &worker_state.version,
            numeric_seed,
            &worker_state.logic_hash,
            &worker_state.retiling_hash,
        )?;
        let mut rng = StdRng::seed_from_u64(numeric_seed);
        let seed = generator::generate(
            settings,
            &worker_state.logic,
            &worker_state.retiling.palette_profiles,
            "desert",
            Some(&worker_state.map_pool),
            metadata,
            Some(deadline),
            &mut rng,
        )?;
        let mut bytes = Vec::new();
        seed.write(&mut bytes)?;
        Ok((seed.metadata.seed_name, bytes, notices, permit))
    })
    .await;
    let (seed, bytes, notices, _permit) = match result {
        Ok(Ok(result)) => result,
        Ok(Err(error)) if error.is::<GenerationTimeout>() => {
            let message = format!(
                "Seed generation timed out after {} seconds.",
                state.timeout.as_secs()
            );
            log::warn!("{message}");
            return HttpResponse::GatewayTimeout().json(json!({ "error": message }));
        }
        Ok(Err(error)) if error.is::<SettingsErrors>() => {
            return HttpResponse::UnprocessableEntity().json(json!({
                "error": error.to_string(),
                "errors": error.downcast_ref::<SettingsErrors>().unwrap().0,
            }));
        }
        Ok(Err(error)) if error.is::<InvalidSettings>() => {
            return HttpResponse::UnprocessableEntity().json(json!({ "error": error.to_string() }));
        }
        error => {
            log::error!("Generating seed: {error:?}");
            return HttpResponse::InternalServerError()
                .json(json!({ "error": "Seed generation failed." }));
        }
    };
    if let Err(error) = state
        .store
        .save_object(&format!("seeds/{seed}.json"), bytes)
        .await
    {
        log::error!("Saving seed {seed}: {error:#}");
        return HttpResponse::InternalServerError()
            .json(json!({ "error": "Could not save the generated seed." }));
    }
    HttpResponse::Created().json(GenerateResponse { seed, notices })
}

/// Serve a seed migrated to the current settings representation; the stored record is unchanged.
pub async fn get_seed(state: web::Data<GenerationState>, name: web::Path<String>) -> HttpResponse {
    let bytes = match load_seed(&state, &name).await {
        Ok(bytes) => bytes,
        Err(response) => return *response,
    };
    match encode_seed_response(&bytes, &state.presets.skill[0].settings) {
        Ok(output) => HttpResponse::Ok()
            .content_type("application/json")
            .body(output),
        Err(error) => {
            log::error!("Reading seed {name}: {error:#}");
            HttpResponse::InternalServerError().json(json!({ "error": "Could not read the seed." }))
        }
    }
}

fn encode_seed_response(bytes: &[u8], current_skill: &SkillSettings) -> anyhow::Result<Vec<u8>> {
    let mut seed = SeedData::read(bytes)?;
    let seed_skill = &mut seed.settings.skill;
    for &tech_id in current_skill.tech.keys() {
        seed_skill.tech.entry(tech_id).or_insert(false);
    }
    for (&room_id, current_notables) in &current_skill.notables {
        let seed_notables = seed_skill.notables.entry(room_id).or_default();
        for &notable_id in current_notables.keys() {
            seed_notables.entry(notable_id).or_insert(false);
        }
    }
    let mut output = Vec::new();
    seed.write(&mut output)?;
    Ok(output)
}

pub async fn get_seed_retiling(
    state: web::Data<GenerationState>,
    name: web::Path<String>,
) -> HttpResponse {
    let bytes = match load_seed(&state, &name).await {
        Ok(bytes) => bytes,
        Err(response) => return *response,
    };
    let result = web::block(move || -> anyhow::Result<Vec<u8>> {
        let seed = SeedData::read(bytes.as_slice())?;
        let catalog = patcher::filter_retiling_catalog(&seed, &state.retiling, &state.patches)?;
        let mut output = Vec::new();
        retiling_catalog::encode_catalog(&catalog, &mut output, 3)?;
        Ok(output)
    })
    .await;
    match result {
        Ok(Ok(bytes)) => HttpResponse::Ok()
            .content_type("application/octet-stream")
            .body(bytes),
        error => {
            log::error!("Preparing retiling catalog for seed {name}: {error:?}");
            HttpResponse::InternalServerError()
                .json(json!({ "error": "Could not prepare the retiling catalog." }))
        }
    }
}

async fn load_seed(state: &GenerationState, name: &str) -> Result<Vec<u8>, Box<HttpResponse>> {
    match state.store.load_object(&format!("seeds/{name}.json")).await {
        Ok(bytes) => Ok(bytes),
        Err(error) => match error.downcast_ref::<object_store::Error>() {
            Some(object_store::Error::NotFound { .. }) => Err(Box::new(
                HttpResponse::NotFound().json(json!({ "error": "Seed not found." })),
            )),
            _ => {
                log::error!("Loading seed {name}: {error:#}");
                Err(Box::new(
                    HttpResponse::InternalServerError()
                        .json(json!({ "error": "Could not load the seed." })),
                ))
            }
        },
    }
}
