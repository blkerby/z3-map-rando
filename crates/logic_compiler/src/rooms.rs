use super::{
    RoomIndices,
    requirements::{Compiler, RequirementContext},
};
use anyhow::{Context, Result, ensure};
use logic_catalog::*;
use source_data::z3_json_data::{self, collect_source_files, read_source};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Default)]
struct EventVertices {
    indices: BTreeMap<TransitionState, EventIndex>,
    entry_vertices: BTreeMap<(VertexIndex, EventIndex, Option<EntranceIndex>), VertexIndex>,
    exit_vertices: BTreeMap<(VertexIndex, EventIndex, Option<EntranceIndex>), VertexIndex>,
}

pub(super) fn compile_rooms(
    source_directory: &Path,
    catalog: &mut LogicCatalog,
    compiler: &Compiler,
    enter_dark_world: &Requirement,
    strict_strat_ids: bool,
) -> Result<BTreeMap<SourceRoomId, RoomIndices>> {
    let mut paths = Vec::new();
    collect_source_files(&source_directory.join("rooms"), &mut paths)?;
    paths.sort();
    let mut source_rooms = Vec::new();
    for path in paths {
        let room: z3_json_data::Room = read_source(&path)?;
        for strat in &room.strats {
            if strat.id.is_some() {
                continue;
            }
            let message = format!(
                "{} ({}): strat {} from {} to {} is missing an ID",
                room.name, room.id.0, strat.name, strat.link[0], strat.link[1],
            );
            ensure!(!strict_strat_ids, "{message}");
            // Cargo also sets OUT_DIR for cargo run, but only build scripts get target cfg variables.
            if std::env::var_os("CARGO_CFG_TARGET_ARCH").is_some() {
                println!("cargo:warning={message}");
            } else {
                eprintln!("warning: {message}");
            }
        }
        source_rooms.push(room);
    }
    source_rooms.sort_by_key(|room| room.id);
    let mut events = EventVertices::default();
    let mut room_indices = BTreeMap::new();
    for source_room in source_rooms {
        let room_id = source_room.id;
        let dungeon_idx = if source_room.room_type == RoomKind::Dungeon {
            let idx = DungeonIndex(catalog.dungeons.len() as u32);
            catalog.dungeons.push(RoomIndex(catalog.rooms.len() as u32));
            Some(idx)
        } else {
            None
        };
        let mut room = Room {
            room_id: Some(room_id),
            name: source_room.name.clone(),
            dark_world_name: source_room.dark_world_name.clone(),
            kind: source_room.room_type,
            dungeon_idx,
            position: source_room.position,
            size: source_room.size,
            edge_segments: std::array::from_fn(|_| Vec::new()),
            obstacles: Vec::new(),
            nodes: Vec::new(),
            strats: Vec::new(),
        };
        let mut indices = RoomIndices {
            dungeon_idx,
            ..RoomIndices::default()
        };
        for obstacle in &source_room.obstacles {
            let obstacle_idx = ObstacleIndex(room.obstacles.len() as u32);
            indices.obstacles.insert(obstacle.id.clone(), obstacle_idx);
            room.obstacles.push(Obstacle {
                name: obstacle.id.clone(),
            });
        }
        for notable in &source_room.notables {
            let notable_idx = NotableIndex(catalog.notables.len() as u32);
            indices.notables.insert(notable.name.clone(), notable_idx);
            catalog.notables.push(NotableDefinition {
                room_idx: RoomIndex(catalog.rooms.len() as u32),
                notable_id: notable.id,
                name: notable.name.clone(),
            });
        }
        compile_room_nodes(&source_room, &mut room, &mut indices, catalog);
        if let Some(edges) = &source_room.edge_variants {
            for (direction, segments) in [&edges.north, &edges.south, &edges.east, &edges.west]
                .into_iter()
                .enumerate()
            {
                for segment in segments {
                    let mut variants = BTreeMap::new();
                    for (name, references) in &segment.supported {
                        let mut endpoints = Vec::new();
                        for reference in references {
                            endpoints.push(match reference {
                                Some(z3_json_data::SourceEdgeReference::Node(id)) => {
                                    BoundaryEndpoint::Node {
                                        light: indices
                                            .vertices
                                            .get(&(*id, Some(World::Light)))
                                            .copied(),
                                        dark: indices
                                            .vertices
                                            .get(&(*id, Some(World::Dark)))
                                            .copied(),
                                    }
                                }
                                Some(z3_json_data::SourceEdgeReference::Return(_name)) => {
                                    BoundaryEndpoint::Return
                                }
                                None => BoundaryEndpoint::Absent,
                            });
                        }
                        variants.insert(name.clone(), endpoints);
                    }
                    room.edge_segments[direction].push(EdgeSegment {
                        variants,
                        priority: segment.priority.clone(),
                    });
                }
            }
        }
        compile_room_items(&source_room, room_id, &mut indices, catalog, compiler)?;
        compile_room_doors(&source_room, &mut indices, catalog);
        compile_room_strats(
            &source_room,
            &mut room,
            &indices,
            catalog,
            compiler,
            &mut events,
            enter_dark_world,
        );
        for node in &source_room.nodes {
            if matches!(node.world, Some(z3_json_data::NodeWorld::Both))
                && node.mirror_point != Some(false)
            {
                catalog.edges.push(Edge {
                    from_vertex_idx: indices.vertices[&(node.id, Some(World::Dark))],
                    to_vertex_idx: indices.vertices[&(node.id, Some(World::Light))],
                    requirement: Requirement::make_and(vec![
                        Requirement::Item(UniqueItem::MagicMirror),
                        Requirement::make_world_warp(World::Light),
                    ]),
                    effects: Box::new([]),
                });
                catalog.edge_metadata.push(EdgeMetadata {
                    origin: EdgeOrigin::ImplicitMirror,
                });
            }
        }
        // The Lake Hylia fairy exchanges an empty bottle for a fairy or golden bee
        // (fairy_ponds.asm). Golden bees have no logical use, so only fairies are modeled.
        if room_id == SourceRoomId(67) {
            let vertex_idx = indices.vertices[&(1, None)];
            catalog.edges.push(Edge {
                from_vertex_idx: vertex_idx,
                to_vertex_idx: vertex_idx,
                requirement: Requirement::make_and(vec![
                    Requirement::CanUseABItems,
                    Requirement::ExchangeBottleForFairy,
                ]),
                effects: Box::new([]),
            });
            catalog.edge_metadata.push(EdgeMetadata {
                origin: EdgeOrigin::LakeHyliaBottleExchange,
            });
        }
        room_indices.insert(room_id, indices);
        catalog.rooms.push(room);
    }
    Ok(room_indices)
}

fn compile_room_nodes(
    source_room: &z3_json_data::Room,
    room: &mut Room,
    indices: &mut RoomIndices,
    catalog: &mut LogicCatalog,
) {
    let room_idx = RoomIndex(catalog.rooms.len() as u32);
    for node in &source_room.nodes {
        let node_idx = NodeIndex(room.nodes.len() as u32);
        room.nodes.push(NodeMetadata {
            node_id: node.id,
            name: node.name.clone(),
            node_type: node
                .node_type
                .map(z3_json_data::SourceNodeType::get_node_type),
            recoil_superbunny: node.recoil_superbunny,
        });
        let worlds: &[Option<World>] = match node.world {
            Some(z3_json_data::NodeWorld::Light) => &[Some(World::Light)],
            Some(z3_json_data::NodeWorld::Dark) => &[Some(World::Dark)],
            Some(z3_json_data::NodeWorld::Both) => &[Some(World::Light), Some(World::Dark)],
            None => &[None],
        };
        for &world in worlds {
            let vertex_idx = VertexIndex(catalog.vertices.len() as u32);
            indices.vertices.insert((node.id, world), vertex_idx);
            catalog.vertices.push(Vertex { room_idx });
            catalog.vertex_metadata.push(VertexMetadata {
                node_idx,
                world,
                origin: VertexOrigin::Node,
            });
            if node.spawn_point.as_deref() == Some("house") {
                catalog.start_vertex_idx = vertex_idx;
            }
            for entrance in &node.entrances {
                if Some(entrance.world.get_world()) == world {
                    let entrance_idx = EntranceIndex(catalog.entrances.len() as u32);
                    indices
                        .entrances
                        .insert((entrance.id, world.unwrap()), entrance_idx);
                    catalog.entrances.push(Entrance {
                        vertex_idx,
                        entrance_id: entrance.id,
                        name: entrance.name.clone(),
                        rom_entrance_id: entrance.rom_entrance_id,
                    });
                }
            }
            for transition in &node.transitions {
                if transition.world.is_none()
                    || transition.world.map(z3_json_data::SourceWorld::get_world) == world
                {
                    catalog.screen_boundaries.push(ScreenBoundary {
                        vertex_idx,
                        direction: transition.edge.get_direction(),
                        span: transition.span,
                        terrain: transition.terrain.clone(),
                    });
                }
            }
            for teleport in &node.teleports {
                if Some(teleport.world.get_world()) == world {
                    indices.teleports.insert(
                        (teleport.id, world.unwrap()),
                        TeleportIndex(catalog.teleports.len() as u32),
                    );
                    catalog.teleports.push(Teleport {
                        vertex_idx,
                        teleport_id: teleport.id,
                        name: teleport.name.clone(),
                    });
                }
            }
            for whirlpool in &node.whirlpools {
                if Some(whirlpool.world.get_world()) == world {
                    indices.whirlpools.insert(
                        (whirlpool.id, world.unwrap()),
                        WhirlpoolIndex(catalog.whirlpools.len() as u32),
                    );
                    catalog.whirlpools.push(Whirlpool {
                        vertex_idx,
                        whirlpool_id: whirlpool.id,
                        name: whirlpool.name.clone(),
                    });
                }
            }
            if let Some(location) = node.flute_location
                && world == Some(World::Light)
            {
                catalog.flute_spots.push(FluteSpot {
                    vertex_idx,
                    location,
                });
            }
        }
    }
}

fn compile_room_items(
    source_room: &z3_json_data::Room,
    room_id: SourceRoomId,
    indices: &mut RoomIndices,
    catalog: &mut LogicCatalog,
    compiler: &Compiler,
) -> Result<()> {
    for item in &source_room.items {
        if item.item == "OcarinaActive" {
            indices.items.insert(item.id, Effect::ActivateOcarina);
            continue;
        }
        if source_data::items::RETIRED_ITEM_LOCATIONS.contains(&ItemLocationId {
            room_id,
            item_id: item.id,
        }) {
            continue;
        }
        let item_location_idx = ItemLocationIndex(catalog.item_locations.len() as u32);
        indices
            .items
            .insert(item.id, Effect::CollectItem(item_location_idx));
        let world = item.world.map(z3_json_data::SourceWorld::get_world);
        catalog.item_locations.push(ItemLocation {
            id: ItemLocationId { room_id, item_id: item.id },
            name: format!("{} - {}", source_room.name, item.location_name),
            sub_area: item.sub_area.clone(),
            pickup_type: item.pickup_type,
            vanilla_item_idx: compiler.items[&item.item],
            loose_key: item.is_loose_key(),
            vertex_idx: *indices
                .vertices
                .get(&(item.item_location, world))
                .with_context(|| {
                    format!(
                        "missing item-location vertex in room {:?} {:?}, item {} {:?}: node {}, world {:?}",
                        room_id,
                        source_room.name,
                        item.id,
                        item.location_name,
                        item.item_location,
                        world,
                    )
                })?,
            // Assigned once the entrance connections are built.
            world: World::Light,
        });
    }
    Ok(())
}

fn compile_room_doors(
    source_room: &z3_json_data::Room,
    indices: &mut RoomIndices,
    catalog: &mut LogicCatalog,
) {
    let room_idx = RoomIndex(catalog.rooms.len() as u32);
    for door in &source_room.locked_doors {
        let door_idx = DoorIndex(catalog.doors.len() as u32);
        indices.doors.insert(door.id, door_idx);
        let lock = match door.key_type {
            z3_json_data::KeyType::Small => LockKind::SmallKey,
            z3_json_data::KeyType::Big => LockKind::BigKey,
            z3_json_data::KeyType::Bomb => LockKind::Bomb,
            z3_json_data::KeyType::BombOrBoots => LockKind::BombOrBoots,
            z3_json_data::KeyType::Boots => LockKind::Boots,
            z3_json_data::KeyType::Glove => LockKind::Glove,
        };
        catalog.doors.push(Door {
            room_idx,
            door_id: door.id,
            name: door.location_name.clone(),
            short_name: door.short_name.clone(),
            key_number: None,
            sub_area: door.sub_area.clone(),
            world: door.world.map(z3_json_data::SourceWorld::get_world),
            lock,
        });
    }
}

fn compile_room_strats(
    source_room: &z3_json_data::Room,
    room: &mut Room,
    indices: &RoomIndices,
    catalog: &mut LogicCatalog,
    compiler: &Compiler,
    events: &mut EventVertices,
    enter_dark_world: &Requirement,
) {
    let room_idx = RoomIndex(catalog.rooms.len() as u32);
    let overworld = source_room.room_type == RoomKind::Overworld;
    for strat in &source_room.strats {
        let strat_idx = StratIndex(room.strats.len() as u32);
        room.strats.push(StratMetadata {
            strat_id: strat.id,
            name: strat.name.clone(),
        });
        let world_pairs = get_strat_world_pairs(strat, overworld, indices);
        let effects = collect_strat_effects(strat, indices, compiler);
        for (from_world, to_world) in world_pairs {
            let ordinary_from = indices.vertices[&(strat.link[0], from_world)];
            let ordinary_to = indices.vertices[&(strat.link[1], to_world)];
            let mut from_vertex_idx = ordinary_from;
            let mut to_vertex_idx = ordinary_to;
            for (event, ordinary_idx, world, is_entry) in [
                (&strat.entrance_state, ordinary_from, from_world, true),
                (&strat.exit_state, ordinary_to, to_world, false),
            ] {
                if let Some(event) = event {
                    let (state, entrance_idx) = match event {
                        z3_json_data::TransitionState::Event { name, entrance_id } => (
                            TransitionState::Event(name.clone()),
                            entrance_id.map(|id| indices.entrances[&(id, world.unwrap())]),
                        ),
                        z3_json_data::TransitionState::Recoil { entrance_id } => (
                            TransitionState::Recoil,
                            Some(indices.entrances[&(*entrance_id, world.unwrap())]),
                        ),
                        z3_json_data::TransitionState::Overhead { class } => {
                            (TransitionState::Overhead(*class), None)
                        }
                        z3_json_data::TransitionState::ComeInNormally {} => {
                            (TransitionState::ComeInNormally, None)
                        }
                        z3_json_data::TransitionState::LeaveNormally {} => {
                            (TransitionState::LeaveNormally, None)
                        }
                    };
                    let event_idx = *events.indices.entry(state.clone()).or_insert_with(|| {
                        let idx = EventIndex(catalog.events.len() as u32);
                        catalog.events.push(state);
                        idx
                    });
                    let vertex_idx = add_event_vertex(
                        catalog,
                        if is_entry {
                            &mut events.entry_vertices
                        } else {
                            &mut events.exit_vertices
                        },
                        ordinary_idx,
                        event_idx,
                        entrance_idx,
                        is_entry,
                    );
                    if is_entry {
                        from_vertex_idx = vertex_idx;
                    } else {
                        to_vertex_idx = vertex_idx;
                    }
                }
            }
            let mut requirements = Vec::new();
            if source_room.room_type == RoomKind::Dungeon
                && !matches!(
                    strat.is_bunny,
                    Some(z3_json_data::Bunny::Yes | z3_json_data::Bunny::Any)
                )
            {
                requirements.push(Requirement::IsLink);
            }
            if (from_world, to_world) == (Some(World::Light), Some(World::Dark)) {
                requirements.push(enter_dark_world.clone());
            }
            requirements.push(compiler.compile_requirements(
                &strat.requires,
                RequirementContext {
                    room: indices,
                    strat_destination_world: to_world,
                },
            ));
            catalog.edges.push(Edge {
                from_vertex_idx,
                to_vertex_idx,
                requirement: Requirement::make_and(requirements),
                effects: effects.clone().into_boxed_slice(),
            });
            catalog.edge_metadata.push(EdgeMetadata {
                origin: EdgeOrigin::Strat {
                    room_idx,
                    strat_idx,
                },
            });
        }
    }
    let mut boundary_vertices = BTreeSet::new();
    for boundary in &catalog.screen_boundaries {
        if catalog.vertex(boundary.vertex_idx).room_idx == room_idx {
            boundary_vertices.insert(boundary.vertex_idx);
        }
    }
    for ordinary_idx in boundary_vertices {
        for class in [OverheadClass::Class1, OverheadClass::Class3] {
            let state = TransitionState::Overhead(class);
            let event_idx = *events.indices.entry(state.clone()).or_insert_with(|| {
                let idx = EventIndex(catalog.events.len() as u32);
                catalog.events.push(state);
                idx
            });
            let from_vertex_idx = add_event_vertex(
                catalog,
                &mut events.entry_vertices,
                ordinary_idx,
                event_idx,
                None,
                true,
            );
            let to_vertex_idx = add_event_vertex(
                catalog,
                &mut events.exit_vertices,
                ordinary_idx,
                event_idx,
                None,
                false,
            );
            let strat_idx = StratIndex(room.strats.len() as u32);
            room.strats.push(StratMetadata {
                strat_id: None,
                name: match class {
                    OverheadClass::Class1 => "Return with Weak Overhead Object",
                    OverheadClass::Class3 => "Return with Strong Overhead Object",
                }
                .to_owned(),
            });
            catalog.edges.push(Edge {
                from_vertex_idx,
                to_vertex_idx,
                requirement: compiler.compile_requirements(
                    &[z3_json_data::Requirement::Named(
                        "canCrossRoomOverheadPickups".to_owned(),
                    )],
                    RequirementContext {
                        room: indices,
                        strat_destination_world: catalog.vertex_metadata(ordinary_idx).world,
                    },
                ),
                effects: Box::new([]),
            });
            catalog.edge_metadata.push(EdgeMetadata {
                origin: EdgeOrigin::Strat {
                    room_idx,
                    strat_idx,
                },
            });
        }
    }
}

fn get_strat_world_pairs(
    strat: &z3_json_data::Strat,
    overworld: bool,
    indices: &RoomIndices,
) -> Vec<(Option<World>, Option<World>)> {
    if !overworld {
        vec![(None, None)]
    } else if let Some(from_world) = strat.from_world {
        vec![(
            Some(from_world.get_world()),
            strat.to_world.map(z3_json_data::SourceWorld::get_world),
        )]
    } else {
        match strat.world.unwrap() {
            z3_json_data::StratWorld::Light => {
                vec![(Some(World::Light), Some(World::Light))]
            }
            z3_json_data::StratWorld::Dark => vec![(Some(World::Dark), Some(World::Dark))],
            z3_json_data::StratWorld::Any => {
                let mut pairs = Vec::new();
                for world in [Some(World::Light), Some(World::Dark)] {
                    if indices.vertices.contains_key(&(strat.link[0], world))
                        && indices.vertices.contains_key(&(strat.link[1], world))
                    {
                        pairs.push((world, world));
                    }
                }
                pairs
            }
        }
    }
}

fn collect_strat_effects(
    strat: &z3_json_data::Strat,
    indices: &RoomIndices,
    compiler: &Compiler,
) -> Vec<Effect> {
    let mut effects = Vec::new();
    for id in &strat.collects_items {
        // Retired item locations have no effect.
        if let Some(&effect) = indices.items.get(id) {
            effects.push(effect);
        }
    }
    for name in &strat.sets_flags {
        effects.push(Effect::SetFlag(compiler.flags[name]));
    }
    for name in &strat.clears_obstacles {
        effects.push(Effect::ClearObstacle(indices.obstacles[name]));
    }
    for name in &strat.resets_obstacles {
        effects.push(Effect::ResetObstacle(indices.obstacles[name]));
    }
    for id in &strat.unlocks_door {
        effects.push(Effect::OpenDoor(indices.doors[id]));
    }
    if let Some(follower) = strat.sets_follower {
        effects.push(Effect::SetFollower(follower.get_follower()));
    }
    if strat.follower_complete.is_some() {
        effects.push(Effect::SetFollower(None));
    }
    // shortcut: grantsItems shield purchases are ignored; add fixed-level grants when modeled.
    effects
}

fn add_event_vertex(
    catalog: &mut LogicCatalog,
    vertices: &mut BTreeMap<(VertexIndex, EventIndex, Option<EntranceIndex>), VertexIndex>,
    ordinary_idx: VertexIndex,
    event_idx: EventIndex,
    entrance_idx: Option<EntranceIndex>,
    is_entry: bool,
) -> VertexIndex {
    let key = (ordinary_idx, event_idx, entrance_idx);
    if let Some(vertex_idx) = vertices.get(&key) {
        return *vertex_idx;
    }
    let vertex_idx = VertexIndex(catalog.vertices.len() as u32);
    let mut metadata = *catalog.vertex_metadata(ordinary_idx);
    metadata.origin = if is_entry {
        VertexOrigin::EventEntry { event_idx }
    } else {
        VertexOrigin::EventExit { event_idx }
    };
    catalog.vertices.push(*catalog.vertex(ordinary_idx));
    catalog.vertex_metadata.push(metadata);
    let endpoint = EventEndpoint {
        vertex_idx,
        event_idx,
        entrance_idx,
    };
    if is_entry {
        catalog.event_entries.push(endpoint);
    } else {
        catalog.event_exits.push(endpoint);
    }
    vertices.insert(key, vertex_idx);
    vertex_idx
}
