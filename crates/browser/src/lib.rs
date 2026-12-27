use common_types::{Item, SourceRoomId};
use generator::{
    graph::{TraversalEdge, TraversalEdgeOrigin},
    inputs::prepare_skill_inputs,
    spoiler::{REFILLS, RouteTarget, SpoilerGrouping, SpoilerReplay, replay_spoiler},
    state::{GlobalState, HealthState, LocalState},
    strat_check::check_room_strats,
};
use link_sprite::{LinkSprite, PREVIEW_HEIGHT, PREVIEW_WIDTH};
use logic_catalog::{
    BoundaryEndpoint, Connection, Direction, DoorIndex, EdgeOrigin, EntranceKind, FlagIndex,
    Follower, ItemLocationIndex, LogicCatalog, MapBoundaryKind, OcarinaState, Requirement, Room,
    RoomIndex, TransitionState, UniqueItem, VertexIndex, VertexOrigin, World,
};
use patcher::{
    map_points::{find_item_tile, locate_entrance},
    retiling::get_edge_openings,
};
use retiling_catalog::Entrance;
use seed_data::{BorderSide, CustomizationSettings, GenerationSettings, SeedData};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

/// Patch a vanilla ROM with a saved seed (JSON), optional override generation settings (empty to
/// use the seed's recorded settings), customization settings (JSON), the ZSPR file of the Link
/// sprite they select (empty for the vanilla sprite), and the catalogs matching this build.
#[wasm_bindgen]
pub fn patch_rom(
    rom: &[u8],
    seed_json: &[u8],
    generation_settings_json: &[u8],
    customization_settings_json: &[u8],
    link_sprite: &[u8],
    retiling_catalog: &[u8],
    patch_catalog: &[u8],
) -> Result<Vec<u8>, JsError> {
    let patch = || -> anyhow::Result<Vec<u8>> {
        let mut seed = SeedData::read(seed_json)?;
        if !generation_settings_json.is_empty() {
            seed.settings = serde_json::from_slice(generation_settings_json)?;
        }
        let link_sprite = if link_sprite.is_empty() {
            None
        } else {
            Some(LinkSprite::read_zspr(link_sprite)?)
        };
        let patch_settings = patcher::PatchSettings {
            customization: CustomizationSettings::read(customization_settings_json)?,
            link_sprite,
            start_location: None,
            quick_boot: false,
        };
        let retiling = retiling_catalog::decode_catalog(retiling_catalog)?;
        let patches = patch_catalog::decode_catalog(patch_catalog)?;
        patcher::patch_rom(rom, &seed, &retiling, &patches, &patch_settings)
    };
    patch().map_err(|error| JsError::new(&format!("{error:#}")))
}

/// Decompress a curated Link sprite to its ZSPR file.
#[wasm_bindgen]
pub fn decompress_link_sprite(data: &[u8]) -> Result<Vec<u8>, JsError> {
    Ok(zstd::decode_all(data)?)
}

/// What the page shows about a Link sprite.
#[wasm_bindgen(getter_with_clone)]
pub struct LinkSpriteSummary {
    pub name: String,
    pub author: String,
    /// PNG image with a row of frames, as in the curated sprites' atlas.
    pub preview: Vec<u8>,
}

/// Read a player's own ZSPR file.
#[wasm_bindgen]
pub fn summarize_link_sprite(data: &[u8]) -> Result<LinkSpriteSummary, JsError> {
    let summarize = || -> anyhow::Result<LinkSpriteSummary> {
        let sprite = LinkSprite::read_zspr(data)?;
        let mut preview = Vec::new();
        let mut encoder =
            png::Encoder::new(&mut preview, PREVIEW_WIDTH as u32, PREVIEW_HEIGHT as u32);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&sprite.render_preview())?;
        writer.finish()?;
        Ok(LinkSpriteSummary {
            name: sprite.name,
            author: sprite.author,
            preview,
        })
    };
    summarize().map_err(|error| JsError::new(&format!("{error:#}")))
}

#[derive(Serialize)]
struct SpoilerOutput {
    rows: Vec<Vec<SpoilerEntry>>,
    unreachable: Vec<SpoilerEntry>,
    /// Location indices of the seed's progression, whatever the grouping.
    needed: Vec<u32>,
    /// The flag of defeating Ganon, as a route target.
    goal_flag: u32,
    /// The row in which Ganon can first be defeated, which may be one past the last row; None
    /// if never.
    goal_row: Option<usize>,
    /// Every item location, in catalog order, for search.
    locations: Vec<SearchLocation>,
    /// Every flag, in catalog order, for search.
    flags: Vec<SearchNamedDiscovery>,
    /// The Ocarina activation, for search.
    ocarina: SearchDiscovery,
    /// Every refill, in the order of `REFILLS`, for search.
    refills: Vec<SearchNamedDiscovery>,
}

#[derive(Serialize)]
struct SearchLocation {
    #[serde(flatten)]
    entry: SpoilerEntry,
    /// Whether the location has a route.
    routable: bool,
}

#[derive(Serialize)]
struct SearchNamedDiscovery {
    /// Catalog flag index or index in `REFILLS`, for route queries.
    index: u32,
    name: String,
    #[serde(flatten)]
    discovery: SearchDiscovery,
}

#[derive(Serialize)]
struct SearchDiscovery {
    /// Whether it has a route; progress held from the start has none.
    routable: bool,
    /// For sphere groupings, the first row at whose start it is set, which may be one past the
    /// last row; None if never, and for progression steps.
    row: Option<usize>,
}

#[derive(Serialize)]
struct SpoilerEntry {
    /// Catalog item location index, for route queries.
    location_idx: u32,
    location: String,
    /// Item kind token, or None for a location without a saved item.
    item: Option<String>,
    /// For a Small Key, its name, giving its dungeon, number, and door.
    key_name: Option<String>,
    /// For a dungeon Map, Compass, or Big Key, the name of its dungeon, and for an overworld Map or
    /// Compass, the name of its world.
    dungeon: Option<String>,
}

#[derive(Serialize)]
struct RouteOutput {
    /// Items held throughout the route, in display order.
    held_items: Vec<HeldItem>,
    /// Location indices of the items collected before the route, including those not held items.
    collected: Vec<u32>,
    rows: Vec<RouteRow>,
}

#[derive(Serialize)]
struct HeldItem {
    /// Item kind token.
    item: &'static str,
    /// Level of a progressive item, 1 for a unique item, and otherwise the total: hearts in
    /// eighths, including Pieces of Heart, and capacities for bombs and arrows.
    amount: u8,
}

/// One step of a route: the node it reaches and the edge taken to reach it.
#[derive(Serialize)]
struct RouteRow {
    /// For a step entering a room or changing world, the connection and the room entered,
    /// such as "West to Swamp Ruins" or "Portal to Ice Lake"; such a step starts a new group of
    /// rows.
    entered: Option<String>,
    /// The node reached, as "<node ID>: <node name>", so it can be found on the room diagrams.
    node: String,
    /// Whether the step returns to the node it leaves from, in the same world.
    stays: bool,
    /// Whether the node is in the Dark World, or in an interior entered from it.
    dark_world: bool,
    /// The strat name, or a name synthesized from the connection kind, such as "Cross West" or
    /// "Flute"; None for the route's start.
    strat: Option<String>,
    /// The room ID of the node reached, for the room's logic page; the synthetic flute hub, the
    /// only room without one, is never reached by a row.
    room_id: u32,
    /// `(room_id, strat_id)` when this step is an authored strat with a logic page.
    #[serde(skip_serializing_if = "Option::is_none")]
    strat_link: Option<(u32, u32)>,
    /// Difficulty of the skills used for the step: an index into the session's skill presets, or
    /// their number if the step needs skills beyond them.
    difficulty: usize,
    /// Flags, opened doors, and Ocarina activation read by the edge's requirement, including
    /// alternatives the route may not have used, then the refills the step uses.
    dependencies: Vec<Dependency>,
    state: RouteState,
    /// Where the edge crosses an overworld entrance, or for a map boundary, points just before
    /// and after it; then for the route's last edge, where its target item sits on the
    /// overworld. Empty for other edges, or for an entrance before the world maps are loaded.
    points: Vec<MapPoint>,
    /// Whether the edge is a warp or starts in an interior, so travel since the previous point
    /// is not drawn as overworld travel.
    indirect: bool,
}

/// A position on the cropped world maps, in their pixels.
#[derive(Clone, Copy, Serialize)]
struct MapPoint {
    world: &'static str,
    x: f32,
    y: f32,
}

/// Pixels cropped from each edge of the 512x512 world maps: three quarters of the clouds around
/// the room grid, which starts 128 pixels in, as on the Logic index page's map. Each 16x16
/// overworld tile is one map pixel.
const MAP_MARGIN: usize = 96;

/// Distance in map pixels of a map boundary crossing's points from the boundary, so the line
/// between them shows the direction of the crossing.
const CROSSING_OFFSET: f32 = 6.0;

#[derive(Serialize)]
struct Dependency {
    name: String,
    /// The route to follow for it, or None for progress held from the start.
    target: Option<TargetJson>,
}

/// A route target as JSON, such as `{"kind": "location", "index": 3}` or `{"kind": "ocarina"}`.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
enum TargetJson {
    Location(u32),
    Flag(u32),
    Door(u32),
    Ocarina,
    /// Index in `REFILLS`.
    Refill(u32),
}

/// Names of `REFILLS`.
const REFILL_NAMES: [&str; REFILLS.len()] = [
    "Magic",
    "Bombs",
    "Arrows",
    "Red Potion",
    "Green Potion",
    "Fairy",
    "Blue Potion",
];

/// Local state after the step. Health, magic, and ammunition are counted from the start.
#[derive(Serialize)]
struct RouteState {
    form: String,
    /// Eighths of a heart consumed, or remaining after a Fairy revival; exactly one is set.
    health_used: Option<u8>,
    health_remaining: Option<u8>,
    /// Base magic points; a full meter holds 128.
    magic_used: u8,
    bombs_used: u8,
    arrows_used: u8,
    bottles_used: u8,
    /// Whether the world flag mismatches the world of the current area.
    fake_world: bool,
    /// Followers that may be present; having none is always possible.
    followers: Vec<&'static str>,
}

/// The logic catalog kept in WebAssembly memory, so the Logic pages can check strats against
/// skill settings.
#[wasm_bindgen]
pub struct LogicSession {
    catalog: LogicCatalog,
    global: GlobalState,
}

#[wasm_bindgen]
impl LogicSession {
    #[wasm_bindgen(constructor)]
    pub fn new(logic_catalog: &[u8]) -> Result<LogicSession, JsError> {
        let catalog = logic_catalog::decode_catalog(logic_catalog)
            .map_err(|error| JsError::new(&format!("{error:#}")))?;
        let global = GlobalState::initialize_full(&catalog);
        Ok(LogicSession { catalog, global })
    }

    /// IDs of the room's strats that pass with the skill settings (JSON), as checked by
    /// `check_room_strats` with everything owned.
    pub fn check_room_strats(&self, room_id: u32, skill_json: &[u8]) -> Result<Vec<u32>, JsError> {
        let check = || -> anyhow::Result<Vec<u32>> {
            let skill = prepare_skill_inputs(&self.catalog, &serde_json::from_slice(skill_json)?)?;
            let mut room_idx = RoomIndex(0);
            while self.catalog.room(room_idx).room_id != Some(SourceRoomId(room_id)) {
                room_idx.0 += 1;
            }
            let passes = check_room_strats(&self.catalog, &self.global, &skill, room_idx);
            let mut strat_ids = Vec::new();
            for (strat, passes) in self.catalog.room(room_idx).strats.iter().zip(passes) {
                if let (Some(strat_id), true) = (strat.strat_id, passes) {
                    strat_ids.push(strat_id);
                }
            }
            Ok(strat_ids)
        };
        check().map_err(|error| JsError::new(&format!("{error:#}")))
    }
}

/// A replayed seed kept in WebAssembly memory, so routes can be traced on demand.
#[wasm_bindgen]
pub struct SpoilerSession {
    catalog: LogicCatalog,
    replay: SpoilerReplay,
    seed: SeedData,
    /// Vanilla overworld door entrances, by vanilla area, once the world maps are loaded from
    /// a ROM.
    entrances: Option<Vec<Vec<Entrance>>>,
}

#[wasm_bindgen]
impl SpoilerSession {
    /// Replay a saved seed (JSON) against the logic catalog matching this build, using optional
    /// override generation settings (empty to use the seed's recorded settings), grouping its
    /// locations into rows as `grouping` selects: `progression`, `collapsed_spheres`, or
    /// `spheres`. Routes weigh their steps by the easiest of `skill_presets_json` that suffices,
    /// an array of the skill settings of each difficulty, easiest first.
    #[wasm_bindgen(constructor)]
    pub fn new(
        seed_json: &[u8],
        generation_settings_json: &[u8],
        skill_presets_json: &[u8],
        logic_catalog: &[u8],
        grouping: &str,
    ) -> Result<SpoilerSession, JsError> {
        let replay = || -> anyhow::Result<SpoilerSession> {
            let seed = SeedData::read(seed_json)?;
            let catalog = logic_catalog::decode_catalog(logic_catalog)?;
            let skill_presets = serde_json::from_slice(skill_presets_json)?;
            let grouping = parse_grouping(grouping)?;
            let replay = if generation_settings_json.is_empty() {
                replay_spoiler(&catalog, &seed, &seed.settings, skill_presets, grouping)?
            } else {
                let settings: GenerationSettings =
                    serde_json::from_slice(generation_settings_json)?;
                replay_spoiler(&catalog, &seed, &settings, skill_presets, grouping)?
            };
            Ok(SpoilerSession {
                catalog,
                replay,
                seed,
                entrances: None,
            })
        };
        replay().map_err(|error| JsError::new(&format!("{error:#}")))
    }

    /// Recompute rows and routes under new generation settings (empty to use the seed's
    /// recorded settings) and grouping, keeping the loaded catalog, graph, and map door
    /// positions.
    pub fn replay(
        &mut self,
        generation_settings_json: &[u8],
        grouping: &str,
    ) -> Result<(), JsError> {
        let mut update = || -> anyhow::Result<()> {
            let grouping = parse_grouping(grouping)?;
            if generation_settings_json.is_empty() {
                self.replay
                    .replay(&self.catalog, &self.seed.settings, grouping)
            } else {
                let settings: GenerationSettings =
                    serde_json::from_slice(generation_settings_json)?;
                self.replay.replay(&self.catalog, &settings, grouping)
            }
        };
        update().map_err(|error| JsError::new(&format!("{error:#}")))
    }

    /// Render the seed's Light and Dark World maps as 320x320 PNGs from a vanilla ROM, the
    /// seed's filtered retiling catalog, and the patch catalog, cropping three quarters of the
    /// clouds around the room grid. Also read the ROM's door positions, so later routes include
    /// door points.
    pub fn load_world_maps(
        &mut self,
        rom: &[u8],
        retiling_catalog: &[u8],
        patch_catalog: &[u8],
    ) -> Result<Vec<js_sys::Uint8Array>, JsError> {
        let mut render = || -> anyhow::Result<Vec<Vec<u8>>> {
            let retiling = retiling_catalog::decode_catalog(retiling_catalog)?;
            let patches = patch_catalog::decode_catalog(patch_catalog)?;
            let layout = patcher::resolve_world_layout(&self.seed, &patches)?;
            let importer = patcher::import::Importer::new(rom.to_vec())?;
            let map = patcher::retiling::compile_world_map(&retiling, &importer, &layout, true)?;
            self.entrances = Some(importer.load_entrances()?);
            map.encode_pngs(MAP_MARGIN)
        };
        let pngs = render().map_err(|error| JsError::new(&format!("{error:#}")))?;
        let mut output = Vec::new();
        for png in pngs {
            output.push(js_sys::Uint8Array::from(png.as_slice()));
        }
        Ok(output)
    }

    /// Return the rows, the unreachable locations, and every route target for search as JSON,
    /// with display names from the catalog.
    pub fn get_rows(&self) -> Result<String, JsError> {
        let describe = || -> anyhow::Result<String> {
            let mut rows = Vec::new();
            for row in &self.replay.rows {
                let mut entries = Vec::new();
                for &location_idx in row {
                    entries.push(create_spoiler_entry(
                        &self.catalog,
                        &self.replay,
                        location_idx,
                    )?);
                }
                rows.push(entries);
            }
            let mut unreachable = Vec::new();
            for &location_idx in &self.replay.unreachable {
                unreachable.push(create_spoiler_entry(
                    &self.catalog,
                    &self.replay,
                    location_idx,
                )?);
            }
            let mut needed = Vec::new();
            for step in &self.replay.progression {
                for location_idx in step {
                    needed.push(location_idx.0);
                }
            }
            let mut locations = Vec::new();
            for index in 0..self.catalog.item_locations.len() {
                let location_idx = ItemLocationIndex(index as u32);
                let target = RouteTarget::ItemLocation(location_idx);
                locations.push(SearchLocation {
                    entry: create_spoiler_entry(&self.catalog, &self.replay, location_idx)?,
                    routable: self.replay.get_route_state(target).is_some(),
                });
            }
            let mut flags = Vec::new();
            for (index, name) in self.catalog.flags.iter().enumerate() {
                let target = RouteTarget::Flag(FlagIndex(index as u32));
                flags.push(SearchNamedDiscovery {
                    index: index as u32,
                    name: name.clone(),
                    discovery: SearchDiscovery {
                        routable: self.replay.get_route_state(target).is_some(),
                        row: self.replay.flag_rows[index],
                    },
                });
            }
            let mut refills = Vec::new();
            for (index, name) in REFILL_NAMES.iter().enumerate() {
                refills.push(SearchNamedDiscovery {
                    index: index as u32,
                    name: (*name).to_owned(),
                    discovery: SearchDiscovery {
                        routable: self
                            .replay
                            .get_route_state(RouteTarget::Refill(index))
                            .is_some(),
                        row: self.replay.refill_rows[index],
                    },
                });
            }
            Ok(serde_json::to_string(&SpoilerOutput {
                rows,
                unreachable,
                needed,
                goal_flag: self.replay.goal_flag.0,
                goal_row: self.replay.goal_row,
                locations,
                flags,
                ocarina: SearchDiscovery {
                    routable: self.replay.get_route_state(RouteTarget::Ocarina).is_some(),
                    row: self.replay.ocarina_row,
                },
                refills,
            })?)
        };
        describe().map_err(|error| JsError::new(&format!("{error:#}")))
    }

    /// Trace a route to a target (JSON, as in a dependency's target), returning its held items
    /// and rows as JSON, or null if none is found.
    pub fn trace_route(&self, target_json: &str) -> Result<String, JsError> {
        let catalog = &self.catalog;
        let target = match serde_json::from_str(target_json)
            .map_err(|error| JsError::new(&error.to_string()))?
        {
            TargetJson::Location(idx) => RouteTarget::ItemLocation(ItemLocationIndex(idx)),
            TargetJson::Flag(idx) => RouteTarget::Flag(FlagIndex(idx)),
            TargetJson::Door(idx) => RouteTarget::Door(DoorIndex(idx)),
            TargetJson::Ocarina => RouteTarget::Ocarina,
            TargetJson::Refill(index) => RouteTarget::Refill(index as usize),
        };
        let interior_worlds = catalog.resolve_interior_worlds(&self.replay.connections);
        let mut output = None;
        if let Some(route) = self.replay.trace_route(catalog, target) {
            let mut route_rows = Vec::new();
            // The edge into the synthetic flute hub, whose step is merged into the next one, out
            // of the hub, so the warp is one step.
            let mut flute_edge = None;
            let mut flute_refills = Vec::new();
            let mut flute_tier = 0;
            for step in route {
                let (room_name, node) = describe_vertex(catalog, step.vertex_idx);
                let room_id = catalog
                    .room(catalog.vertex(step.vertex_idx).room_idx)
                    .room_id
                    .map(|id| id.0);
                let world = catalog
                    .vertex_metadata(step.vertex_idx)
                    .world
                    .or(interior_worlds[catalog.vertex(step.vertex_idx).room_idx.0 as usize]);
                let dark_world = world == Some(World::Dark);
                let Some(index) = step.edge else {
                    route_rows.push(RouteRow {
                        entered: Some(format!("Start at {room_name}")),
                        node,
                        dark_world,
                        stays: false,
                        strat: None,
                        room_id: room_id.unwrap(),
                        strat_link: None,
                        difficulty: step.tier,
                        dependencies: Vec::new(),
                        state: describe_state(&step.state),
                        points: Vec::new(),
                        indirect: false,
                    });
                    continue;
                };
                let edge = &self.replay.graph.outgoing[index.from_vertex_idx.0 as usize]
                    [index.outgoing_idx];
                if step.vertex_idx == catalog.flute_hub_vertex_idx {
                    flute_edge = Some(edge);
                    flute_refills = step.refills;
                    flute_tier = step.tier;
                    continue;
                }
                let first_edge = flute_edge.take().unwrap_or(edge);
                let stays = catalog.vertex(index.from_vertex_idx).room_idx
                    == catalog.vertex(step.vertex_idx).room_idx
                    && catalog.vertex_metadata(index.from_vertex_idx).node_idx
                        == catalog.vertex_metadata(step.vertex_idx).node_idx
                    && catalog.vertex_metadata(index.from_vertex_idx).world
                        == catalog.vertex_metadata(step.vertex_idx).world;
                // For a flute warp, both edges' requirements count; repeated names are skipped.
                let mut dependencies = Vec::new();
                for requirement in [&first_edge.edge.requirement, &edge.edge.requirement] {
                    collect_dependencies(catalog, &self.replay, requirement, &mut dependencies);
                }
                for refill in flute_refills.drain(..).chain(step.refills) {
                    dependencies.push(Dependency {
                        name: REFILL_NAMES[refill].to_owned(),
                        target: Some(TargetJson::Refill(refill as u32)),
                    });
                }
                let strat_link = match first_edge.origin {
                    TraversalEdgeOrigin::Catalog(edge_idx) => {
                        match catalog.edge_metadata(edge_idx).origin {
                            EdgeOrigin::Strat {
                                room_idx,
                                strat_idx,
                            } => {
                                let room = catalog.room(room_idx);
                                match (room.room_id, room.strat(strat_idx).strat_id) {
                                    (Some(room_id), Some(strat_id)) => Some((room_id.0, strat_id)),
                                    _ => None,
                                }
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let (strat, entered) =
                    describe_edge(catalog, &self.replay.connections, first_edge, room_name);
                route_rows.push(RouteRow {
                    entered,
                    node,
                    dark_world,
                    stays,
                    strat: Some(strat),
                    room_id: room_id.unwrap(),
                    strat_link,
                    difficulty: step.tier.max(std::mem::take(&mut flute_tier)),
                    dependencies,
                    state: describe_state(&step.state),
                    points: self.locate_edge(edge).unwrap_or_default(),
                    indirect: check_indirect(catalog, &self.replay.connections, first_edge),
                });
            }
            if let RouteTarget::ItemLocation(location_idx) = target
                && let Some(point) = self.locate_item(location_idx)
                && let Some(last) = route_rows.last_mut()
            {
                last.points.push(point);
            }
            let global = self.replay.get_route_state(target).unwrap();
            let mut collected = Vec::new();
            for (index, &is_collected) in global.collected_item_locations.iter().enumerate() {
                if is_collected {
                    collected.push(index as u32);
                }
            }
            output = Some(RouteOutput {
                held_items: list_held_items(global),
                collected,
                rows: route_rows,
            });
        }
        serde_json::to_string(&output).map_err(|error| JsError::new(&error.to_string()))
    }
}

impl SpoilerSession {
    /// Place a position in 16x16 tiles from an overworld room's top-left on the maps, at the
    /// room's position in the seed's layout.
    fn locate_tile(&self, vertex_idx: VertexIndex, tile_x: f32, tile_y: f32) -> Option<MapPoint> {
        let room = self.catalog.room(self.catalog.vertex(vertex_idx).room_idx);
        let world = match self.catalog.vertex_metadata(vertex_idx).world? {
            World::Light => "light",
            World::Dark => "dark",
        };
        let [x, y] = self.find_room_cell(room)?;
        // A map cell is one 32x32-tile area.
        let origin = 128 - MAP_MARGIN;
        Some(MapPoint {
            world,
            x: (origin + usize::from(x) * 32) as f32 + tile_x,
            y: (origin + usize::from(y) * 32) as f32 + tile_y,
        })
    }

    /// Find an overworld room's top-left cell in the seed's layout.
    fn find_room_cell(&self, room: &Room) -> Option<[u8; 2]> {
        for seed_room in &self.seed.rooms {
            if Some(seed_room.room_id) == room.room_id {
                return seed_room.position;
            }
        }
        None
    }

    /// Locate the crossing of a side of an overworld vertex's room, `along` 16x16 tiles from the
    /// side's north or west end, as points just before and after it, so the line between them
    /// shows the direction of travel. A route leaving and returning comes straight back, so it has
    /// only the point before.
    fn locate_crossing(
        &self,
        vertex_idx: VertexIndex,
        direction: Direction,
        along: f32,
        returns: bool,
    ) -> Option<Vec<MapPoint>> {
        let room = self.catalog.room(self.catalog.vertex(vertex_idx).room_idx);
        let [width, height] = room.size?;
        let (width, height) = (f32::from(width) * 16.0, f32::from(height) * 16.0);
        // The boundary's position and the direction of travel across it.
        let (x, y, dx, dy) = match direction {
            Direction::North => (along, 0.0, 0.0, -1.0),
            Direction::South => (along, height, 0.0, 1.0),
            Direction::East => (width, along, 1.0, 0.0),
            Direction::West => (0.0, along, -1.0, 0.0),
        };
        let boundary = self.locate_tile(vertex_idx, x, y)?;
        let mut before = boundary;
        before.x -= dx * CROSSING_OFFSET;
        before.y -= dy * CROSSING_OFFSET;
        if returns {
            return Some(vec![before]);
        }
        let mut after = boundary;
        after.x += dx * CROSSING_OFFSET;
        after.y += dy * CROSSING_OFFSET;
        Some(vec![before, after])
    }

    /// Locate where an edge crosses a map boundary or overworld entrance.
    fn locate_edge(&self, edge: &TraversalEdge) -> Option<Vec<MapPoint>> {
        let (TraversalEdgeOrigin::Connection(connection_idx)
        | TraversalEdgeOrigin::MirrorSuperbunny(connection_idx)) = edge.origin
        else {
            return None;
        };
        match &self.replay.connections[connection_idx] {
            Connection::MapBoundary {
                endpoints,
                kind,
                direction,
            } => {
                let vertex_idx = edge.edge.from_vertex_idx;
                let room_idx = self.catalog.vertex(vertex_idx).room_idx;
                let room = self.catalog.room(room_idx);
                let travel = get_travel_direction(&self.catalog, endpoints, *direction, room_idx);
                let side = match travel {
                    Direction::North => 0,
                    Direction::South => 1,
                    Direction::East => 2,
                    Direction::West => 3,
                };
                // The position along the side, in 16x16 tiles: the center of the source vertex's
                // opening in its segment's selected variant, or the segment's middle where the
                // variant's geometry is unknown. A segment spans one map cell, and only segments
                // facing the other endpoint's room count. Where the vertex still has several
                // openings, such as both of a dual-small variant's, the first is used.
                let [cell_x, cell_y] = self.find_room_cell(room)?;
                let [width, height] = room.size?;
                // Sizes count 16x16-tile screens, two per cell.
                let cells_wide = u8::try_from(width / 2).ok()?;
                let cells_high = u8::try_from(height / 2).ok()?;
                let other_idx = if endpoints[0] == vertex_idx {
                    endpoints[1]
                } else {
                    endpoints[0]
                };
                let other_room = self.catalog.room(self.catalog.vertex(other_idx).room_idx);
                let [other_x, other_y] = self.find_room_cell(other_room)?;
                let [other_width, other_height] = other_room.size?;
                let mut along = None;
                'segments: for (segment, edge_segment) in
                    room.edge_segments[side].iter().enumerate()
                {
                    let segment_cells = u8::try_from(segment).ok()?;
                    // The cell across the border; a return leads back into the same room.
                    let [across_x, across_y] = match side {
                        0 => [cell_x + segment_cells, cell_y.wrapping_sub(1)],
                        1 => [cell_x + segment_cells, cell_y + cells_high],
                        2 => [cell_x + cells_wide, cell_y + segment_cells],
                        _ => [cell_x.wrapping_sub(1), cell_y + segment_cells],
                    };
                    if !matches!(kind, MapBoundaryKind::Return)
                        && !((other_x..other_x + u8::try_from(other_width / 2).ok()?)
                            .contains(&across_x)
                            && (other_y..other_y + u8::try_from(other_height / 2).ok()?)
                                .contains(&across_y))
                    {
                        continue;
                    }
                    // The cell west or north of the border, as the seed records it.
                    let border = match side {
                        0 => cell_y
                            .checked_sub(1)
                            .map(|y| ([cell_x + segment_cells, y], BorderSide::South)),
                        1 => Some((
                            [cell_x + segment_cells, cell_y + cells_high - 1],
                            BorderSide::South,
                        )),
                        2 => Some((
                            [cell_x + cells_wide - 1, cell_y + segment_cells],
                            BorderSide::East,
                        )),
                        _ => cell_x
                            .checked_sub(1)
                            .map(|x| ([x, cell_y + segment_cells], BorderSide::East)),
                    };
                    let mut selected = None;
                    for map_border in &self.seed.borders {
                        if Some((map_border.position, map_border.side)) == border {
                            selected = Some(map_border.variant.as_str());
                        }
                    }
                    let holds_vertex = |endpoint: &BoundaryEndpoint| {
                        matches!(endpoint, BoundaryEndpoint::Node { light, dark }
                            if *light == Some(vertex_idx) || *dark == Some(vertex_idx))
                    };
                    let segment_start = segment as f32 * 32.0;
                    if let Some(selected) = selected {
                        let openings = get_edge_openings(side < 2, selected);
                        for (index, endpoint) in edge_segment.variants[selected].iter().enumerate()
                        {
                            // A light-and-mirror crossing starts from the ordinary Light World
                            // role, or for a Mirror crossing, the Dark World Mirror spot.
                            let role = match kind {
                                MapBoundaryKind::Mirror => 1,
                                _ => 0,
                            };
                            if !holds_vertex(endpoint)
                                || (selected == "light-and-mirror" && index != role)
                            {
                                continue;
                            }
                            // Openings are measured in 8x8 tiles.
                            along = Some(match openings.get(index) {
                                Some(&(start, end)) => segment_start + (start + end) as f32 / 4.0,
                                None => segment_start + 16.0,
                            });
                            break 'segments;
                        }
                    } else {
                        // A vanilla layout has no borders, so use the segment's middle.
                        let mut holds = false;
                        for endpoints in edge_segment.variants.values() {
                            holds |= endpoints.iter().any(holds_vertex);
                        }
                        if holds {
                            along = Some(segment_start + 16.0);
                            break;
                        }
                    }
                }
                self.locate_crossing(
                    vertex_idx,
                    travel,
                    along?,
                    matches!(kind, MapBoundaryKind::Return),
                )
            }
            // A vanilla layout's crossings between overworld rooms. Each boundary's span runs along
            // its own room's side, so take the source's.
            Connection::ScreenBoundary { endpoints } => {
                let vertex_idx = edge.edge.from_vertex_idx;
                let room_idx = self.catalog.vertex(vertex_idx).room_idx;
                for endpoint in endpoints {
                    let boundary = &self.catalog.screen_boundaries[endpoint.0 as usize];
                    if self.catalog.vertex(boundary.vertex_idx).room_idx == room_idx {
                        let along = (boundary.span[0] + boundary.span[1]) / 2.0;
                        return self.locate_crossing(vertex_idx, boundary.direction, along, false);
                    }
                }
                None
            }
            Connection::Entrance { entrance_idx, .. } => {
                let entrance = self.catalog.entrance(*entrance_idx);
                let room = self
                    .catalog
                    .room(self.catalog.vertex(entrance.vertex_idx).room_idx);
                let [x, y] = room.position?;
                let mut area = usize::from(y) * 8 + usize::from(x);
                if self.catalog.vertex_metadata(entrance.vertex_idx).world == Some(World::Dark) {
                    area += 0x40;
                }
                let [x, y] =
                    locate_entrance(self.entrances.as_ref()?, area, entrance.rom_entrance_id)?;
                self.locate_tile(entrance.vertex_idx, x, y)
                    .map(|point| vec![point])
            }
            _ => None,
        }
    }

    /// Locate an item that sits on the overworld.
    fn locate_item(&self, location_idx: ItemLocationIndex) -> Option<MapPoint> {
        let location = self.catalog.item_location(location_idx);
        let [x, y] = find_item_tile(location.id)?;
        self.locate_tile(location.vertex_idx, x, y)
    }
}

/// The direction of travel across a map boundary from a room, given the direction from its
/// first endpoint to its second.
fn get_travel_direction(
    catalog: &LogicCatalog,
    endpoints: &[VertexIndex; 2],
    direction: Direction,
    from_room_idx: RoomIndex,
) -> Direction {
    // A reverse edge starts in the second endpoint's room.
    if catalog.vertex(endpoints[0]).room_idx == from_room_idx {
        return direction;
    }
    match direction {
        Direction::North => Direction::South,
        Direction::South => Direction::North,
        Direction::East => Direction::West,
        Direction::West => Direction::East,
    }
}

/// Whether an edge is a warp or starts in an interior.
fn check_indirect(
    catalog: &LogicCatalog,
    connections: &[Connection],
    edge: &TraversalEdge,
) -> bool {
    if catalog
        .vertex_metadata(edge.edge.from_vertex_idx)
        .world
        .is_none()
    {
        return true;
    }
    match edge.origin {
        TraversalEdgeOrigin::Catalog(edge_idx) => matches!(
            catalog.edge_metadata(edge_idx).origin,
            EdgeOrigin::ImplicitMirror | EdgeOrigin::ImplicitFlute
        ),
        TraversalEdgeOrigin::Connection(connection_idx) => matches!(
            connections[connection_idx],
            Connection::Teleport { .. } | Connection::Whirlpool { .. }
        ),
        TraversalEdgeOrigin::MirrorSuperbunny(_) => false,
        TraversalEdgeOrigin::FakeFlute(_) | TraversalEdgeOrigin::SaveAndQuit => true,
    }
}

const FOLLOWER_NAMES: [(Follower, &str); 6] = [
    (Follower::Zelda, "Zelda"),
    (Follower::OldMan, "Old Man"),
    (Follower::Blind, "Blind"),
    (Follower::Dwarf, "Dwarf"),
    (Follower::PurpleChest, "Purple Chest"),
    (Follower::SuperBomb, "Super Bomb"),
];

/// Describe the local state after a route step.
fn describe_state(state: &LocalState) -> RouteState {
    let mut followers = Vec::new();
    for (follower, name) in FOLLOWER_NAMES {
        if state.possible_followers.0 & (1 << follower as u8) != 0 {
            followers.push(name);
        }
    }
    let (health_used, health_remaining) = match state.health {
        HealthState::Consumed(used) => (Some(used), None),
        HealthState::Remaining(remaining) => (None, Some(remaining)),
    };
    RouteState {
        form: format!("{:?}", state.form),
        health_used,
        health_remaining,
        magic_used: state.magic_used,
        bombs_used: state.bombs_used,
        arrows_used: state.arrows_used,
        bottles_used: state.bottles_used,
        fake_world: state.fake_world,
        followers,
    }
}

/// Return a vertex's room name, using the Dark World name in the Dark World, and its node as
/// "<node ID>: <node name>", with any event it belongs to.
fn describe_vertex(catalog: &LogicCatalog, vertex_idx: VertexIndex) -> (&str, String) {
    let room = catalog.room(catalog.vertex(vertex_idx).room_idx);
    let metadata = catalog.vertex_metadata(vertex_idx);
    let room_name = match (metadata.world, &room.dark_world_name) {
        (Some(World::Dark), Some(dark_world_name)) => dark_world_name,
        _ => &room.name,
    };
    let node_metadata = room.node(metadata.node_idx);
    let mut node = format!("{}: {}", node_metadata.node_id, node_metadata.name);
    if let VertexOrigin::EventEntry { event_idx } | VertexOrigin::EventExit { event_idx } =
        metadata.origin
        && let TransitionState::Event(event) = catalog.get_transition_state(event_idx)
    {
        node += &format!(" [{event}]");
    }
    (room_name, node)
}

/// Describe an edge by the strat name, or a name synthesized from the connection kind, and for
/// an edge entering a room or changing world, by the connection and the room it enters.
fn describe_edge(
    catalog: &LogicCatalog,
    connections: &[Connection],
    edge: &TraversalEdge,
    room_name: &str,
) -> (String, Option<String>) {
    let from_room_idx = catalog.vertex(edge.edge.from_vertex_idx).room_idx;
    let (name, entered) = match edge.origin {
        TraversalEdgeOrigin::Catalog(edge_idx) => match catalog.edge_metadata(edge_idx).origin {
            EdgeOrigin::Strat {
                room_idx,
                strat_idx,
            } => {
                let name = catalog.room(room_idx).strat(strat_idx).name.clone();
                // Strats changing world within a room are portals into the Dark World and Mirror
                // warps back.
                let to_world = catalog.vertex_metadata(edge.edge.to_vertex_idx).world;
                if catalog.vertex_metadata(edge.edge.from_vertex_idx).world == to_world {
                    return (name, None);
                }
                if to_world == Some(World::Dark) {
                    (name, format!("Portal to {room_name}"))
                } else {
                    (name, format!("Mirror to {room_name}"))
                }
            }
            EdgeOrigin::ImplicitMirror => ("Mirror".to_owned(), format!("Mirror to {room_name}")),
            EdgeOrigin::ImplicitFlute => ("Flute".to_owned(), format!("Flute to {room_name}")),
            EdgeOrigin::LakeHyliaBottleExchange => return ("Bottle exchange".to_owned(), None),
        },
        TraversalEdgeOrigin::Connection(connection_idx) => match &connections[connection_idx] {
            Connection::MapBoundary {
                endpoints,
                kind,
                direction,
            } => {
                let direction = get_travel_direction(catalog, endpoints, *direction, from_room_idx);
                match kind {
                    MapBoundaryKind::Ordinary => (
                        format!("Cross {direction:?}"),
                        format!("{direction:?} to {room_name}"),
                    ),
                    MapBoundaryKind::Mirror => (
                        format!("Mirror {direction:?}"),
                        format!("Mirror {direction:?} to {room_name}"),
                    ),
                    MapBoundaryKind::Return => {
                        return (format!("Leave {direction:?} and return"), None);
                    }
                }
            }
            Connection::Entrance {
                kind, entrance_idx, ..
            } => {
                let entrance = catalog.entrance(*entrance_idx);
                let outside = catalog.vertex(entrance.vertex_idx).room_idx == from_room_idx;
                match kind {
                    EntranceKind::Drop => ("Drop".to_owned(), format!("Drop into {room_name}")),
                    EntranceKind::Door if outside => {
                        ("Door".to_owned(), format!("Enter {room_name}"))
                    }
                    EntranceKind::Door => ("Door".to_owned(), format!("Exit to {room_name}")),
                }
            }
            Connection::Teleport { .. } => {
                ("Teleport".to_owned(), format!("Teleport to {room_name}"))
            }
            Connection::Whirlpool { .. } => {
                ("Whirlpool".to_owned(), format!("Whirlpool to {room_name}"))
            }
            Connection::ScreenBoundary { endpoints } => {
                // Each boundary's direction is the side of its own room, so take the source's.
                let mut direction = None;
                for endpoint in endpoints {
                    let boundary = &catalog.screen_boundaries[endpoint.0 as usize];
                    if catalog.vertex(boundary.vertex_idx).room_idx == from_room_idx {
                        direction = Some(boundary.direction);
                    }
                }
                let direction = direction.unwrap();
                (
                    format!("Cross {direction:?}"),
                    format!("{direction:?} to {room_name}"),
                )
            }
        },
        TraversalEdgeOrigin::MirrorSuperbunny(_) => {
            ("Mirror Superbunny".to_owned(), format!("Enter {room_name}"))
        }
        TraversalEdgeOrigin::FakeFlute(_) => (
            "Fake Flute".to_owned(),
            format!("Fake Flute to {room_name}"),
        ),
        TraversalEdgeOrigin::SaveAndQuit => (
            "Save and quit".to_owned(),
            format!("Save and quit to {room_name}"),
        ),
    };
    (name, Some(entered))
}

/// Collect the progress a requirement reads that earlier exploration, rather than inventory,
/// provides.
fn collect_dependencies(
    catalog: &LogicCatalog,
    replay: &SpoilerReplay,
    requirement: &Requirement,
    dependencies: &mut Vec<Dependency>,
) {
    let (name, target) = match requirement {
        Requirement::And(children) | Requirement::Or(children) => {
            for child in children {
                collect_dependencies(catalog, replay, child, dependencies);
            }
            return;
        }
        Requirement::Flag(idx) => (catalog.flag(*idx).to_owned(), Some(RouteTarget::Flag(*idx))),
        Requirement::Door(idx) => {
            let door = catalog.door(*idx);
            let room = &catalog.room(door.room_idx).name;
            // A Small Key door is named by its key, as the key's pickup message names it.
            let name = match (&door.short_name, door.key_number) {
                (Some(short_name), Some(number)) => format!("{room} key {number} to {short_name}"),
                _ => format!("{room} - {}", door.name),
            };
            (name, replay.resolve_door(catalog, *idx))
        }
        Requirement::Ocarina(OcarinaState::Active) => {
            ("Ocarina activated".to_owned(), Some(RouteTarget::Ocarina))
        }
        _ => return,
    };
    for dependency in dependencies.iter() {
        if dependency.name == name {
            return;
        }
    }
    let mut target_json = None;
    if let Some(target) = target
        && replay.get_route_state(target).is_some()
    {
        target_json = Some(match target {
            RouteTarget::ItemLocation(idx) => TargetJson::Location(idx.0),
            RouteTarget::Flag(idx) => TargetJson::Flag(idx.0),
            RouteTarget::Door(idx) => TargetJson::Door(idx.0),
            RouteTarget::Ocarina => TargetJson::Ocarina,
            RouteTarget::Refill(refill) => TargetJson::Refill(refill as u32),
        });
    }
    dependencies.push(Dependency {
        name,
        target: target_json,
    });
}

/// Parse a row grouping token.
fn parse_grouping(grouping: &str) -> anyhow::Result<SpoilerGrouping> {
    Ok(match grouping {
        "progression" => SpoilerGrouping::Progression,
        "collapsed_spheres" => SpoilerGrouping::CollapsedSpheres,
        "spheres" => SpoilerGrouping::Spheres,
        _ => anyhow::bail!("unknown spoiler grouping {grouping:?}"),
    })
}

/// Unique items shown as equipment, with their item kind tokens, in display order.
const EQUIPMENT: [(UniqueItem, &str); 21] = [
    (UniqueItem::Hookshot, "hookshot"),
    (UniqueItem::FireRod, "fire_rod"),
    (UniqueItem::IceRod, "ice_rod"),
    (UniqueItem::Bombos, "bombos"),
    (UniqueItem::Ether, "ether"),
    (UniqueItem::Quake, "quake"),
    (UniqueItem::Lamp, "lamp"),
    (UniqueItem::Hammer, "hammer"),
    (UniqueItem::Shovel, "shovel"),
    (UniqueItem::BugCatchingNet, "bug_catching_net"),
    (UniqueItem::BookOfMudora, "book_of_mudora"),
    (UniqueItem::Mushroom, "mushroom"),
    (UniqueItem::MagicPowder, "magic_powder"),
    (UniqueItem::CaneOfSomaria, "cane_of_somaria"),
    (UniqueItem::CaneOfByrna, "cane_of_byrna"),
    (UniqueItem::Cape, "cape"),
    (UniqueItem::MagicMirror, "magic_mirror"),
    (UniqueItem::PegasusBoots, "pegasus_boots"),
    (UniqueItem::Flippers, "flippers"),
    (UniqueItem::MoonPearl, "moon_pearl"),
    (UniqueItem::HalfMagic, "half_magic"),
];

const PRIZES: [(UniqueItem, &str); 10] = [
    (UniqueItem::PendantOfCourage, "pendant_of_courage"),
    (UniqueItem::PendantOfPower, "pendant_of_power"),
    (UniqueItem::PendantOfWisdom, "pendant_of_wisdom"),
    (UniqueItem::Crystal1, "crystal1"),
    (UniqueItem::Crystal2, "crystal2"),
    (UniqueItem::Crystal3, "crystal3"),
    (UniqueItem::Crystal4, "crystal4"),
    (UniqueItem::Crystal5, "crystal5"),
    (UniqueItem::Crystal6, "crystal6"),
    (UniqueItem::Crystal7, "crystal7"),
];

/// List the items held in a global state, except for keys.
fn list_held_items(global: &GlobalState) -> Vec<HeldItem> {
    let mut bow_level = 0;
    for item in [UniqueItem::Bow, UniqueItem::SilverArrows] {
        if global.unique_items[item as usize] {
            bow_level += 1;
        }
    }
    let mut amounts = vec![
        ("sword", global.sword_level),
        ("shield", global.shield_level),
        ("glove", global.glove_level),
        ("mail", global.mail_level),
        ("boomerang", global.boomerang_level),
        ("bow", bow_level),
    ];
    for (item, name) in EQUIPMENT {
        if global.unique_items[item as usize] {
            amounts.push((name, 1));
        }
    }
    if global.ocarina != OcarinaState::Missing {
        amounts.push(("ocarina", 1));
    }
    amounts.push(("bottle", global.bottles_owned));
    // A Piece of Heart is two eighths of a heart.
    let hearts = global.health_capacity + 2 * global.heart_pieces;
    amounts.push(("heart_container", hearts));
    amounts.push(("bomb_capacity_upgrade", global.bomb_capacity));
    amounts.push(("arrow_capacity_upgrade", global.arrow_capacity));
    for (item, name) in PRIZES {
        if global.unique_items[item as usize] {
            amounts.push((name, 1));
        }
    }

    let mut held_items = Vec::new();
    for (item, amount) in amounts {
        if amount > 0 {
            held_items.push(HeldItem { item, amount });
        }
    }
    held_items
}

fn create_spoiler_entry(
    catalog: &LogicCatalog,
    replay: &SpoilerReplay,
    location_idx: ItemLocationIndex,
) -> anyhow::Result<SpoilerEntry> {
    let item = replay.items[location_idx.0 as usize];
    let mut item_name = None;
    let mut key_name = None;
    let mut dungeon = None;
    if let Some(item) = item {
        // An item kind serializes as its token string.
        item_name = Some(
            serde_json::to_value(item.get_kind())?
                .as_str()
                .unwrap()
                .to_owned(),
        );
        if let Item::OverworldMap(world) | Item::OverworldCompass(world) = item {
            dungeon = Some(
                match world {
                    World::Light => "Light World",
                    World::Dark => "Dark World",
                }
                .to_owned(),
            );
        }
        if let Item::DungeonMap(room_id) | Item::DungeonCompass(room_id) | Item::BigKey(room_id) =
            item
        {
            for room in &catalog.rooms {
                if room.room_id == Some(room_id) {
                    dungeon = Some(room.name.clone());
                }
            }
        }
        if let Item::SmallKey(door_id) = item {
            for catalog_door in &catalog.doors {
                let room = &catalog.rooms[catalog_door.room_idx.0 as usize];
                if room.room_id == Some(door_id.room_id)
                    && catalog_door.door_id == door_id.door_id
                    && let (Some(short_name), Some(number)) =
                        (&catalog_door.short_name, catalog_door.key_number)
                {
                    key_name = Some(format!("{} key {number} to {short_name}", room.name));
                }
            }
        }
    }
    Ok(SpoilerEntry {
        location_idx: location_idx.0,
        location: catalog.item_locations[location_idx.0 as usize].name.clone(),
        item: item_name,
        key_name,
        dungeon,
    })
}
