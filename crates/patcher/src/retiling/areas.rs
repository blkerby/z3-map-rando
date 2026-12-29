use crate::graphics::encode_bgr555;
use anyhow::{Context, Result, bail, ensure};
use retiling_catalog::{
    Background, CutsceneAction, CutsceneEvent, Entrance, Layer, RetilingCatalog, Secret,
    SecretKind, Sprite, SpriteKind, merge_entrances,
    resolved::{Bg1Variant, Placement, SelectedAreas, StateLayer, ThemeArea, ThemeCutscene},
};
use seed_data::WorldLayout;
use std::collections::{BTreeMap, BTreeSet};

/// Whether the layer is shown only after its area's event, as an overworld overlay.
pub fn is_overworld_overlay(area_id: usize, layer: &Layer) -> bool {
    matches!(
        (area_id, layer.name.as_str()),
        (0x02, "Lumberjack")
            | (0x07, "Turtle Rock Portal")
            | (0x18, "Bird Statue")
            | (0x3b | 0x7b, "Drained")
            | (0x58, "Thieves' Town")
            | (0x5b, "Pyramid Hole")
            | (0x62, "Hidden Stairs")
    ) && layer.background == Background::Bg2
}

/// The entrances that remain after merging, each of which must have a kind and tiles.
fn resolve_entrances(entrances: BTreeMap<u16, Entrance>, area_name: &str) -> Result<Vec<Entrance>> {
    let mut result = Vec::new();
    for entrance in entrances.into_values() {
        if entrance.removed {
            continue;
        }
        if entrance.kind.is_none() || entrance.tiles.is_none() {
            bail!(
                "entrance ${:02X} in {area_name} has no kind or tiles",
                entrance.destination
            );
        }
        result.push(entrance);
    }
    Ok(result)
}

pub(super) fn select_areas(
    catalog: &RetilingCatalog,
    layout: &WorldLayout,
) -> Result<SelectedAreas> {
    let mut result = Vec::new();
    let mut background_colors = [0x8000; 0xa0];
    let mut bg1_variants = Vec::new();
    let mut background_settings = BTreeMap::new();
    let mut cutscenes = Vec::new();
    let mut found_cutscenes = [false; 5];
    let themes = layout.build_area_themes();
    for (name, source) in &catalog.areas {
        let Some(area_id) = source.vanilla_map_id else {
            continue;
        };
        let Some(theme_name) = themes.get(&area_id) else {
            continue;
        };
        let area = &source.themes[*theme_name];
        let area_id = usize::from(area_id);
        let edges = layout.get_area_edges(area_id as u8);
        let mut source_scripts = Vec::new();
        let mut cutscene_layer_names = BTreeSet::new();
        for source in &area.cutscenes {
            let (trigger, expected_area) = match source.event {
                CutsceneEvent::PalaceOfDarknessEntranceOpened => (1, 0x5e),
                CutsceneEvent::SkullWoodsEntranceOpened => (2, 0x40),
                CutsceneEvent::MiseryMireEntranceOpened => (3, 0x70),
                CutsceneEvent::TurtleRockEntranceOpened => (4, 0x47),
                CutsceneEvent::GanonsTowerEntranceOpened => (5, 0x43),
            };
            ensure!(
                area_id == expected_area,
                "cutscene event {:?} belongs to area ${expected_area:02X}, not ${:02X}",
                source.event,
                area_id,
            );
            ensure!(
                !found_cutscenes[trigger - 1],
                "duplicate cutscene event {:?}",
                source.event,
            );
            ensure!(
                matches!(source.actions.last(), Some(CutsceneAction::End)),
                "cutscene event {:?} must end with an end action",
                source.event,
            );
            found_cutscenes[trigger - 1] = true;
            for action in &source.actions {
                if let CutsceneAction::Draw { layer } = action {
                    cutscene_layer_names.insert(layer.clone());
                }
            }
            source_scripts.push((trigger as u8, source.actions.clone()));
        }
        let mut area_palettes = BTreeSet::new();
        let mut area_extra_tiles = BTreeSet::new();
        let width = usize::from(area.layers[0].grid.width);
        let height = usize::from(area.layers[0].grid.height);
        let mut area_tiles = vec![vec![None; width]; height];
        let mut map_tiles = vec![None; (width / 16) * (height / 16)];
        let mut intro_map_tiles = if area_id < 0x40 {
            map_tiles.clone()
        } else {
            Vec::new()
        };
        let mut bg1_layers = Vec::new();
        let mut cutscene_layers = BTreeMap::new();
        let mut overworld_overlay = None;
        let mut entrances: BTreeMap<u16, Entrance> = BTreeMap::new();
        let mut secret_kinds = BTreeMap::new();
        let mut sprite_kinds = BTreeMap::new();
        let mut sprite_kinds_after_agahnim = BTreeMap::new();
        for layer in &area.layers {
            if !edges.is_empty()
                && !retiling_catalog::condition::evaluate_condition(
                    layer
                        .condition
                        .as_deref()
                        .filter(|condition| !condition.trim().is_empty())
                        .unwrap_or("true"),
                    &edges,
                    &catalog.conditions.edge_variants,
                    &catalog.conditions.edge_variant_aliases,
                    &catalog.conditions.slot_aliases,
                )?
            {
                continue;
            }
            // Without edges, as in the vanilla layout, only Main is drawn and Main's entrances,
            // secrets, and sprites apply.
            if !edges.is_empty() || layer.name == "Main" {
                merge_entrances(&mut entrances, &layer.entrances);
                for secret in &layer.secrets {
                    secret_kinds.insert(secret.tile, secret.kind);
                }
                for sprite in &layer.sprites {
                    sprite_kinds.insert(sprite.tile, sprite.kind);
                }
                for sprite in layer
                    .sprites_after_agahnim
                    .as_ref()
                    .unwrap_or(&layer.sprites)
                {
                    sprite_kinds_after_agahnim.insert(sprite.tile, sprite.kind);
                }
            }
            if layer.background == Background::Bg2
                && (!edges.is_empty() || layer.name == "Main")
                && let Some(map) = &layer.map
            {
                for placement in &map.tiles {
                    let index = usize::from(placement.y) * usize::from(map.width)
                        + usize::from(placement.x);
                    map_tiles[index] = Some(Placement {
                        palette: placement.palette,
                        tile: usize::from(placement.tile),
                        flip: placement.flip as u8,
                    });
                    if area_id < 0x40 && layer.name == "Main" {
                        intro_map_tiles[index] = map_tiles[index];
                    }
                }
            }
            let mut layer_tiles = vec![vec![None; width]; height];
            for placement in &layer.grid.tiles {
                layer_tiles[usize::from(placement.y)][usize::from(placement.x)] = Some(Placement {
                    palette: placement.palette,
                    tile: usize::from(placement.tile),
                    flip: placement.flip as u8,
                });
            }
            let is_overworld_overlay = is_overworld_overlay(area_id, layer);
            if cutscene_layer_names.contains(&layer.name) || is_overworld_overlay {
                ensure!(
                    layer.background == Background::Bg2,
                    "cutscene layer {} must use BG2: {}",
                    layer.name,
                    name,
                );
                let mut placements = Vec::with_capacity(width * height);
                for row in &layer_tiles {
                    for &placement in row {
                        placements.push(placement);
                    }
                }
                for placement in placements.iter().flatten() {
                    area_palettes.insert(placement.palette);
                    area_extra_tiles.insert((placement.palette, placement.tile));
                }
                let state_layer = StateLayer { placements };
                if is_overworld_overlay {
                    overworld_overlay = Some(state_layer.clone());
                }
                if cutscene_layer_names.contains(&layer.name) {
                    cutscene_layers.insert(layer.name.clone(), state_layer);
                }
                continue;
            }
            match layer.background {
                Background::Bg1 => bg1_layers.push((layer.name.clone(), layer_tiles)),
                Background::Bg2 if !edges.is_empty() || layer.name == "Main" => {
                    for y in 0..height {
                        for x in 0..width {
                            if layer_tiles[y][x].is_some() {
                                area_tiles[y][x] = layer_tiles[y][x];
                            }
                        }
                    }
                }
                Background::Bg2 => {}
            }
        }
        for layer in &cutscene_layer_names {
            ensure!(
                cutscene_layers.contains_key(layer),
                "cutscene references missing layer {layer}: {}",
                name,
            );
        }
        for (trigger, actions) in source_scripts {
            cutscenes.push(ThemeCutscene {
                trigger,
                area: area_id,
                actions,
                layers: cutscene_layers.clone(),
            });
        }

        if area_id == 0x00 || area_id == 0x80 {
            for (name, tiles) in bg1_layers {
                let mut placements = Vec::with_capacity(width * height);
                for row in tiles {
                    placements.extend(row);
                }
                for placement in placements.iter().flatten() {
                    area_palettes.insert(placement.palette);
                    area_extra_tiles.insert((placement.palette, placement.tile));
                }
                bg1_variants.push(Bg1Variant {
                    name,
                    area: area_id,
                    width,
                    height,
                    placements,
                });
            }
        } else if !bg1_layers.is_empty() {
            let mut tiles = vec![vec![None; width]; height];
            for (_, layer_tiles) in bg1_layers {
                for y in 0..height {
                    for x in 0..width {
                        if layer_tiles[y][x].is_some() {
                            tiles[y][x] = layer_tiles[y][x];
                        }
                    }
                }
            }
            let mut placements = Vec::with_capacity(width * height);
            for row in tiles {
                placements.extend(row);
            }
            for placement in placements.iter().flatten() {
                area_palettes.insert(placement.palette);
                area_extra_tiles.insert((placement.palette, placement.tile));
            }
            bg1_variants.push(Bg1Variant {
                name: "BG1".to_string(),
                area: area_id,
                width,
                height,
                placements,
            });
        }

        for map_y in 0..height / 64 {
            for map_x in 0..width / 64 {
                let id = area_id + map_x + map_y * 8;
                background_colors[id] = encode_bgr555(area.background.color);
                background_settings.insert(id, area.background.clone());
            }
        }
        let mut placements = Vec::with_capacity(width * height);
        for (y, row) in area_tiles.into_iter().enumerate() {
            for (x, placement) in row.into_iter().enumerate() {
                let placement = placement
                    .with_context(|| format!("transparent BG2 tile at ({x}, {y}): {}", name))?;
                area_palettes.insert(placement.palette);
                placements.push(placement);
            }
        }
        let mut secrets = Vec::new();
        for (tile, kind) in secret_kinds {
            if kind != SecretKind::None {
                secrets.push(Secret { tile, kind });
            }
        }
        result.push(ThemeArea {
            map_tiles,
            intro_map_tiles,
            id: area_id,
            width,
            height,
            placements,
            palettes: area_palettes,
            extra_tiles: area_extra_tiles,
            overworld_overlay,
            entrances: resolve_entrances(entrances, name)?,
            secrets,
            sprites: collect_sprites(sprite_kinds),
            sprites_after_agahnim: collect_sprites(sprite_kinds_after_agahnim),
        });
    }
    for found in found_cutscenes {
        ensure!(
            found,
            "world layout must define all five dungeon entrance cutscenes",
        );
    }
    result.sort_by_key(|area| area.id);
    for area in &mut result {
        for placement in &mut area.placements {
            placement.canonicalize_flip(&catalog.palettes);
        }
        if let Some(layer) = &mut area.overworld_overlay {
            for placement in layer.placements.iter_mut().flatten() {
                placement.canonicalize_flip(&catalog.palettes);
            }
        }
    }
    for variant in &mut bg1_variants {
        for placement in variant.placements.iter_mut().flatten() {
            placement.canonicalize_flip(&catalog.palettes);
        }
    }
    for cutscene in &mut cutscenes {
        for layer in cutscene.layers.values_mut() {
            for placement in layer.placements.iter_mut().flatten() {
                placement.canonicalize_flip(&catalog.palettes);
            }
        }
    }
    Ok(SelectedAreas {
        areas: result,
        background_colors,
        bg1_variants,
        background_settings,
        cutscenes,
    })
}

/// The openings of an edge variant on one segment, as half-open ranges of 8x8 tiles along the
/// segment, in the order of the variant's node references; empty for closed variants.
/// Panics for a variant or orientation without an entry; `check_overworld_edge_geometry`
/// calls this for every supported variant on every overworld edge.
/// Specialized variants' ranges were measured from the composed collision of the rooms
/// supporting them and include water; the guessed ones are noted.
pub fn get_edge_openings(north_south: bool, variant: &str) -> &'static [(usize, usize)] {
    match (north_south, variant) {
        (true, "small-1") => &[(14, 20)],
        (true, "small-2") => &[(46, 52)],
        (true, "dual-small") => &[(14, 20), (46, 52)],
        (true, "wide") => &[(14, 52)],
        (false, "small-1") => &[(16, 21)],
        (false, "small-2") => &[(48, 53)],
        (false, "dual-small") => &[(16, 21), (48, 53)],
        (false, "wide") => &[(16, 53)],
        // Only east/west dual-upper edges exist to measure; north/south assumes dual-small's.
        (true, "dual-upper") => &[(14, 20), (46, 52)],
        (false, "dual-upper") => &[(16, 21), (48, 53)],
        (false, "light-only") => &[(48, 53)],
        // By role: the ordinary Light World path, then the Dark World Mirror spot and the
        // isolated Light World ledge, which both cross at the ledge's opening.
        (false, "light-and-mirror") => &[(48, 53), (30, 43), (30, 43)],
        (false, "horizontal-water-land") => &[(17, 22), (25, 50)],
        (false, "horizontal-water-land-v2") => &[(11, 14), (17, 24)],
        (false, "horizontal-water-land-v3") => &[(37, 43), (47, 59)],
        // The land side also has a ledge-bounded run at (24, 31).
        (false, "horizontal-land-water") => &[(16, 21), (41, 50)],
        (true, "vertical-water-land") => &[(21, 27), (32, 58)],
        (true, "vertical-water-land-v2") => &[(39, 45), (50, 54)],
        (true, "land-water-land") => &[(12, 32), (37, 41), (46, 54)],
        // Land, then water: the role order, not map order. Land lies on both sides of the
        // water; the larger northern run is a guess.
        (false, "lake") => &[(16, 25), (31, 41)],
        // The passage below the house.
        (false, "split-house") => &[(56, 61)],
        (_, "closed") => &[],
        _ => panic!("no edge openings for {variant}"),
    }
}

#[cfg(test)]
mod tests;

/// List the sprites that remain once all layers are applied.
fn collect_sprites(kinds: BTreeMap<[u8; 2], SpriteKind>) -> Vec<Sprite> {
    let mut sprites = Vec::new();
    for (tile, kind) in kinds {
        if kind != SpriteKind::None {
            sprites.push(Sprite { tile, kind });
        }
    }
    sprites
}
