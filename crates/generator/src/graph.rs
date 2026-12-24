//! Shared world topology for the preliminary key pass and normal traversal.

use crate::{interpreter::collect_requirement_dependencies, state::GlobalDependency};
use common_types::{Item, allows_frog_dwarf};
use hashbrown::{HashMap, HashSet};
use logic_catalog::{
    Ammo, Connection, CrystalGoal, Edge, EdgeIndex, Effect, EntranceIndex, EntranceKind, Equipment,
    EventEndpoint, Follower, FollowerMask, ItemLocationIndex, LogicCatalog, MapBoundaryKind,
    OverheadClass, PrizeKind, Requirement, SourceRoomId, TransitionState, UniqueItem, VertexIndex,
    VertexOrigin, World,
};
use seed_data::EndgameSettings;

pub(crate) const BUNNY_WORLD: World = World::Dark;

/// Overworld areas, as room and world, whose crossings can use the mosaic transition, where Fake
/// Flute crashes the game: vanilla always uses it at Lost Woods and Skull Woods, and the patched
/// game also does where rain starts or stops (see `CheckOverworldMosaicTransition` in
/// `overworld_camera_alignment.asm`). Which areas show no rain depends on their themes: under the
/// only supported theme, just the Pyramid.
const MOSAIC_AREAS: [(SourceRoomId, World); 3] = [
    (SourceRoomId(1), World::Light), // Lost Woods
    (SourceRoomId(1), World::Dark),  // Skull Woods
    (SourceRoomId(18), World::Dark), // Pyramid of Power
];

#[derive(Debug)]
pub struct TraversalGraph {
    /// Catalog vertices only; outgoing edges retain catalog/connection order.
    pub outgoing: Vec<Vec<TraversalEdge>>,
    pub start_vertex_idx: VertexIndex,
    /// Reverse global-read index over the final adjacency, shared across candidates.
    pub(crate) dependencies: HashMap<GlobalDependency, Vec<TraversalEdgeIndex>>,
}

/// An edge's position in the expanded outgoing adjacency, independent of catalog IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TraversalEdgeIndex {
    pub from_vertex_idx: VertexIndex,
    pub outgoing_idx: usize,
}

#[derive(Debug)]
pub struct TraversalEdge {
    pub edge: Edge,
    pub origin: TraversalEdgeOrigin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraversalEdgeOrigin {
    Catalog(EdgeIndex),
    /// Index into the selected connection slice, not necessarily vanilla connections.
    Connection(usize),
    /// Using the Magic Mirror while entering a door, to become Superbunny; indexed like
    /// `Connection`.
    MirrorSuperbunny(usize),
    /// Opening the flute map with the Blue Potion during a crossing between overworld areas,
    /// leading to the flute hub; indexed like `Connection`.
    FakeFlute(usize),
    /// Return to the start with follower loss, obstacle reset, and full health
    /// expressed through requirements. Other resource usage is preserved.
    SaveAndQuit,
}

#[derive(Clone, Copy)]
struct ConnectionEndpoint {
    vertex_idx: VertexIndex,
    entrance_idx: Option<EntranceIndex>,
}

impl ConnectionEndpoint {
    fn match_event(&self, catalog: &LogicCatalog, event: &EventEndpoint) -> bool {
        if self.entrance_idx != event.entrance_idx {
            return false;
        }
        // State vertices share the ordinary endpoint's room, node, and world.
        self.entrance_idx.is_some()
            || (catalog.vertex(self.vertex_idx).room_idx
                == catalog.vertex(event.vertex_idx).room_idx
                && catalog.vertex_metadata(self.vertex_idx).node_idx
                    == catalog.vertex_metadata(event.vertex_idx).node_idx
                && catalog.vertex_metadata(self.vertex_idx).world
                    == catalog.vertex_metadata(event.vertex_idx).world)
    }
}

impl TraversalGraph {
    /// Attach each Great Fairy location's upgrade prerequisite to its collection edges and
    /// register any new global dependencies.
    pub fn apply_fairy_upgrades(
        &mut self,
        catalog: &LogicCatalog,
        fairy_items: &[(ItemLocationIndex, Item)],
    ) {
        for &(location_idx, item) in fairy_items {
            let prerequisite = match item {
                Item::Boomerang => Requirement::Equipment {
                    equipment: Equipment::Boomerang,
                    minimum_level: 1,
                },
                Item::Mail => Requirement::Equipment {
                    equipment: Equipment::Mail,
                    minimum_level: 1,
                },
                Item::Shield => Requirement::Equipment {
                    equipment: Equipment::Shield,
                    minimum_level: 1,
                },
                Item::Sword => Requirement::Equipment {
                    equipment: Equipment::Sword,
                    minimum_level: 1,
                },
                Item::Bow => Requirement::Item(UniqueItem::Bow),
                Item::Glove => Requirement::Equipment {
                    equipment: Equipment::Glove,
                    minimum_level: 1,
                },
                Item::BombCapacityUpgrade => Requirement::AmmoCapacity {
                    kind: Ammo::Bomb,
                    minimum: 1,
                },
                Item::ArrowCapacityUpgrade => Requirement::AmmoCapacity {
                    kind: Ammo::Arrow,
                    minimum: 1,
                },
                _ => continue,
            };
            let mut new_dependencies = HashSet::new();
            collect_requirement_dependencies(catalog, &prerequisite, &mut new_dependencies);
            for (vertex_idx, outgoing) in self.outgoing.iter_mut().enumerate() {
                for (outgoing_idx, edge) in outgoing.iter_mut().enumerate() {
                    let mut collects = false;
                    for effect in &edge.edge.effects {
                        if matches!(*effect, Effect::CollectItem(idx) if idx == location_idx) {
                            collects = true;
                            break;
                        }
                    }
                    if !collects {
                        continue;
                    }
                    let existing = std::mem::replace(&mut edge.edge.requirement, Requirement::Free);
                    edge.edge.requirement =
                        Requirement::make_and(vec![prerequisite.clone(), existing]);
                    let edge_idx = TraversalEdgeIndex {
                        from_vertex_idx: VertexIndex(vertex_idx as u32),
                        outgoing_idx,
                    };
                    for &dependency in &new_dependencies {
                        let edges = self.dependencies.entry(dependency).or_default();
                        if !edges.contains(&edge_idx) {
                            edges.push(edge_idx);
                        }
                    }
                }
            }
        }
    }

    fn add_edge(
        &mut self,
        catalog: &LogicCatalog,
        endgame: &EndgameSettings,
        mut edge: Edge,
        origin: TraversalEdgeOrigin,
    ) {
        apply_crystal_goals(&mut edge.requirement, endgame);
        let source_room_idx = catalog.vertex(edge.from_vertex_idx).room_idx;
        let destination_room_idx = catalog.vertex(edge.to_vertex_idx).room_idx;
        if origin == TraversalEdgeOrigin::SaveAndQuit || source_room_idx != destination_room_idx {
            let reset = Requirement::ResetObstacles(destination_room_idx);
            edge.requirement = Requirement::make_and(vec![edge.requirement, reset]);
        }
        self.outgoing[edge.from_vertex_idx.0 as usize].push(TraversalEdge { edge, origin });
    }
}

/// Replace each crystal goal with the seed's crystal count.
fn apply_crystal_goals(requirement: &mut Requirement, endgame: &EndgameSettings) {
    match requirement {
        Requirement::And(children) | Requirement::Or(children) => {
            for child in children.iter_mut() {
                apply_crystal_goals(child, endgame);
            }
        }
        Requirement::CrystalGoal(goal) => {
            let minimum = match goal {
                CrystalGoal::GanonsTower => endgame.ganons_tower_crystals,
                CrystalGoal::Ganon => endgame.ganon_crystals,
                CrystalGoal::SuperBomb => endgame.super_bomb_crystals,
            };
            *requirement = Requirement::PrizeCount {
                kind: PrizeKind::Crystal,
                minimum,
            };
        }
        _ => {}
    }
}

/// Expand a selected layout without changing catalog vertices, edges, or connections.
/// Pass `catalog.vanilla_connections` for the current vanilla world layout.
pub fn build_graph(
    catalog: &LogicCatalog,
    connections: &[Connection],
    endgame: &EndgameSettings,
) -> TraversalGraph {
    let mut graph = TraversalGraph {
        outgoing: Vec::new(),
        start_vertex_idx: catalog.start_vertex_idx,
        dependencies: HashMap::new(),
    };
    for _ in &catalog.vertices {
        graph.outgoing.push(Vec::new());
    }

    // Start with the edges in the catalog (room-local edges and flute travel).
    for (index, edge) in catalog.edges.iter().enumerate() {
        graph.add_edge(
            catalog,
            endgame,
            edge.clone(),
            TraversalEdgeOrigin::Catalog(EdgeIndex(index as u32)),
        );
    }

    // Now add edges for cross-room connections.
    let mut fake_flute_vertices = HashSet::new();
    for (connection_idx, connection) in connections.iter().enumerate() {
        let is_door = matches!(
            connection,
            Connection::Entrance {
                kind: EntranceKind::Door,
                ..
            }
        );
        let is_crossing = get_crossing_endpoints(catalog, connection).is_some();
        expand_connection(catalog, connection, |mut edge| {
            let metadata = catalog.vertex_metadata(edge.from_vertex_idx);
            // Fake Flute only lands in the Light World, so only it needs the check.
            if metadata.world == Some(World::Light) {
                edge.requirement =
                    Requirement::make_and(vec![Requirement::FakeWorld(false), edge.requirement]);
            }
            let in_recoil = matches!(
                metadata.origin,
                VertexOrigin::EventExit { event_idx }
                    if matches!(catalog.get_transition_state(event_idx), TransitionState::Recoil)
            );
            graph.add_edge(
                catalog,
                endgame,
                edge.clone(),
                TraversalEdgeOrigin::Connection(connection_idx),
            );
            // The Magic Mirror only works in the Dark World, and cannot be used during recoil.
            // This edge follows the ordinary one, which routes prefer when the form is the same.
            if is_door && metadata.world == Some(World::Dark) && !in_recoil {
                graph.add_edge(
                    catalog,
                    endgame,
                    Edge {
                        requirement: Requirement::make_and(vec![
                            edge.requirement.clone(),
                            catalog.enter_with_mirror.clone(),
                        ]),
                        ..edge
                    },
                    TraversalEdgeOrigin::MirrorSuperbunny(connection_idx),
                );
            }
            // Every crossing from a vertex leads to the same flute hub, so one edge is enough.
            if is_crossing
                && matches!(metadata.origin, VertexOrigin::Node)
                && !check_mosaic(catalog, edge.from_vertex_idx)
                && !check_mosaic(catalog, edge.to_vertex_idx)
                && fake_flute_vertices.insert(edge.from_vertex_idx)
            {
                // The world flag stays unchanged, while the flute spots are in the Light World.
                graph.add_edge(
                    catalog,
                    endgame,
                    Edge {
                        from_vertex_idx: edge.from_vertex_idx,
                        to_vertex_idx: catalog.flute_hub_vertex_idx,
                        requirement: Requirement::make_and(vec![
                            Requirement::FakeWorld(false),
                            catalog.fake_flute.clone(),
                            Requirement::SetFakeWorld(metadata.world == Some(World::Dark)),
                        ]),
                        effects: Box::new([]),
                    },
                    TraversalEdgeOrigin::FakeFlute(connection_idx),
                );
            }
        });
    }

    // Crossing from a fake Light World leads to the Dark World, where the world flag matches
    // again. This needs the same opening in both worlds.
    let get_node = |vertex_idx| {
        (
            catalog.vertex(vertex_idx).room_idx,
            catalog.vertex_metadata(vertex_idx).node_idx,
        )
    };
    let mut dark_destinations = HashMap::new();
    for connection in connections {
        if let Some([first, second]) = get_crossing_endpoints(catalog, connection)
            && catalog.vertex_metadata(first).world == Some(World::Dark)
        {
            dark_destinations.insert([get_node(first), get_node(second)], second);
            dark_destinations.insert([get_node(second), get_node(first)], first);
        }
    }
    for (connection_idx, connection) in connections.iter().enumerate() {
        let Some([first, second]) = get_crossing_endpoints(catalog, connection) else {
            continue;
        };
        if catalog.vertex_metadata(first).world != Some(World::Light) {
            continue;
        }
        for [from, to] in [[first, second], [second, first]] {
            if let Some(&dark_vertex_idx) = dark_destinations.get(&[get_node(from), get_node(to)]) {
                graph.add_edge(
                    catalog,
                    endgame,
                    Edge {
                        from_vertex_idx: from,
                        to_vertex_idx: dark_vertex_idx,
                        requirement: Requirement::make_and(vec![
                            Requirement::FakeWorld(true),
                            Requirement::SetFakeWorld(false),
                        ]),
                        effects: Box::new([]),
                    },
                    TraversalEdgeOrigin::Connection(connection_idx),
                );
            }
        }
    }

    for index in 0..catalog.vertices.len() {
        // A forced-exit strat cannot finish until it crosses the screen boundary.
        if let VertexOrigin::EventExit { event_idx } = catalog.vertex_metadata[index].origin
            && matches!(
                catalog.get_transition_state(event_idx),
                TransitionState::LeaveNormally
            )
        {
            continue;
        }
        graph.add_edge(
            catalog,
            endgame,
            Edge {
                from_vertex_idx: VertexIndex(index as u32),
                to_vertex_idx: catalog.start_vertex_idx,
                requirement: Requirement::make_and(vec![
                    Requirement::LoseFollowers(FollowerMask::make([
                        Follower::Zelda,
                        Follower::OldMan,
                        Follower::Blind,
                        Follower::Dwarf,
                        Follower::PurpleChest,
                        Follower::SuperBomb,
                    ])),
                    Requirement::ResetHealthToFull,
                    Requirement::ResetForm {
                        world: World::Light,
                        only_with_pearl: false,
                    },
                    Requirement::SetFakeWorld(false),
                ]),
                effects: Box::new([]),
            },
            TraversalEdgeOrigin::SaveAndQuit,
        );
    }
    for (vertex_idx, outgoing) in graph.outgoing.iter().enumerate() {
        for (outgoing_idx, edge) in outgoing.iter().enumerate() {
            let mut dependencies = HashSet::new();
            collect_requirement_dependencies(catalog, &edge.edge.requirement, &mut dependencies);
            for effect in &edge.edge.effects {
                let dependency = match *effect {
                    Effect::CollectItem(idx) => GlobalDependency::ItemLocation(idx),
                    Effect::SetFlag(idx) => GlobalDependency::Flag(idx),
                    Effect::OpenDoor(idx) => GlobalDependency::Door(idx),
                    Effect::ActivateOcarina => GlobalDependency::Ocarina,
                    Effect::ClearObstacle(_)
                    | Effect::ResetObstacle(_)
                    | Effect::SetFollower(_) => continue,
                };
                dependencies.insert(dependency);
            }
            for dependency in dependencies {
                graph
                    .dependencies
                    .entry(dependency)
                    .or_default()
                    .push(TraversalEdgeIndex {
                        from_vertex_idx: VertexIndex(vertex_idx as u32),
                        outgoing_idx,
                    });
            }
        }
    }
    graph
}

/// Return the endpoints of an ordinary crossing between overworld areas, which are in one world.
fn get_crossing_endpoints(
    catalog: &LogicCatalog,
    connection: &Connection,
) -> Option<[VertexIndex; 2]> {
    match connection {
        Connection::MapBoundary {
            endpoints,
            kind: MapBoundaryKind::Ordinary,
            ..
        } => Some(*endpoints),
        Connection::ScreenBoundary { endpoints } => Some([
            catalog.screen_boundaries[endpoints[0].0 as usize].vertex_idx,
            catalog.screen_boundaries[endpoints[1].0 as usize].vertex_idx,
        ]),
        _ => None,
    }
}

fn check_mosaic(catalog: &LogicCatalog, vertex_idx: VertexIndex) -> bool {
    let room_id = catalog.room(catalog.vertex(vertex_idx).room_idx).room_id;
    let world = catalog.vertex_metadata(vertex_idx).world;
    MOSAIC_AREAS
        .iter()
        .any(|&(id, area_world)| Some(id) == room_id && Some(area_world) == world)
}

/// Return whether every item location has a path from the start, ignoring requirements. This
/// cheaply screens layouts before their graph is built and the full traversal check runs. It
/// leaves out crossings from a fake Light World, so it also rejects a layout with an area that
/// only they can reach.
pub fn check_item_locations_connected(catalog: &LogicCatalog, connections: &[Connection]) -> bool {
    let mut connection_targets = vec![Vec::new(); catalog.vertices.len()];
    for connection in connections {
        expand_connection(catalog, connection, |edge| {
            connection_targets[edge.from_vertex_idx.0 as usize].push(edge.to_vertex_idx);
        });
    }
    let mut visited = vec![false; catalog.vertices.len()];
    let mut collected = vec![false; catalog.item_locations.len()];
    let mut stack = vec![catalog.start_vertex_idx];
    visited[catalog.start_vertex_idx.0 as usize] = true;
    while let Some(vertex_idx) = stack.pop() {
        let paths = &catalog.vertex_paths[vertex_idx.0 as usize];
        for &location_idx in &paths.item_locations {
            collected[location_idx.0 as usize] = true;
        }
        let targets = &connection_targets[vertex_idx.0 as usize];
        for &target in paths.targets.iter().chain(targets) {
            if !visited[target.0 as usize] {
                visited[target.0 as usize] = true;
                stack.push(target);
            }
        }
    }
    !collected.contains(&false)
}

/// Report each edge that a selected connection contributes to the graph, including the edges
/// that carry transition events across it.
fn expand_connection(catalog: &LogicCatalog, connection: &Connection, mut add: impl FnMut(Edge)) {
    let (first, second, bidirectional, requirement) = match connection {
        Connection::MapBoundary {
            endpoints, kind, ..
        } => (
            ConnectionEndpoint {
                vertex_idx: endpoints[0],
                entrance_idx: None,
            },
            ConnectionEndpoint {
                vertex_idx: endpoints[1],
                entrance_idx: None,
            },
            matches!(kind, MapBoundaryKind::Ordinary),
            match kind {
                MapBoundaryKind::Ordinary => Requirement::Free,
                MapBoundaryKind::Mirror => Requirement::make_and(vec![
                    Requirement::Item(UniqueItem::MagicMirror),
                    Requirement::ResetForm {
                        world: catalog.vertex_metadata(endpoints[1]).world.unwrap(),
                        only_with_pearl: false,
                    },
                ]),
                MapBoundaryKind::Return => {
                    Requirement::ResetObstacles(catalog.vertex(endpoints[0]).room_idx)
                }
            },
        ),
        Connection::Entrance {
            kind,
            entrance_idx,
            interior_vertex_idx,
        } => {
            let requirement = match kind {
                EntranceKind::Door => {
                    let mut lost = FollowerMask::make([
                        Follower::OldMan,
                        Follower::Blind,
                        Follower::PurpleChest,
                        Follower::SuperBomb,
                    ]);
                    // Discard followers that cannot enter; they can be lost whenever needed.
                    if catalog
                        .entrance(*entrance_idx)
                        .rom_entrance_id
                        .is_some_and(|id| !allows_frog_dwarf(id))
                    {
                        lost.0 |= 1 << Follower::Dwarf as u8;
                    }
                    Requirement::LoseFollowers(lost)
                }
                EntranceKind::Drop => Requirement::make_and(vec![
                    catalog.fall_to_lower_floor.clone(),
                    Requirement::LoseFollowers(FollowerMask::make([Follower::SuperBomb])),
                ]),
            };
            (
                ConnectionEndpoint {
                    vertex_idx: catalog.entrance(*entrance_idx).vertex_idx,
                    entrance_idx: Some(*entrance_idx),
                },
                ConnectionEndpoint {
                    vertex_idx: *interior_vertex_idx,
                    entrance_idx: None,
                },
                matches!(kind, EntranceKind::Door),
                requirement,
            )
        }
        Connection::Teleport {
            from_vertex_idx,
            teleport_idx,
            requirement,
        } => {
            let destination = catalog.teleports[teleport_idx.0 as usize].vertex_idx;
            let world = catalog.vertex_metadata(destination).world.unwrap();
            let room = catalog.room(catalog.vertex(*from_vertex_idx).room_idx);
            let arrival = match room.room_id {
                // Chris Houlihan Room
                Some(SourceRoomId(60)) => Requirement::make_and(vec![
                    Requirement::LoseFollowers(FollowerMask::make([Follower::Blind])),
                    Requirement::ResetForm {
                        world,
                        only_with_pearl: true,
                    },
                ]),
                // Agahnim 2 in Ganon's Tower
                Some(SourceRoomId(140)) => Requirement::SetLink,
                _ => Requirement::ResetForm {
                    world,
                    only_with_pearl: false,
                },
            };
            (
                ConnectionEndpoint {
                    vertex_idx: *from_vertex_idx,
                    entrance_idx: None,
                },
                ConnectionEndpoint {
                    vertex_idx: destination,
                    entrance_idx: None,
                },
                false,
                Requirement::make_and(vec![requirement.clone(), arrival]),
            )
        }
        Connection::Whirlpool { endpoints } => (
            ConnectionEndpoint {
                vertex_idx: catalog.whirlpools[endpoints[0].0 as usize].vertex_idx,
                entrance_idx: None,
            },
            ConnectionEndpoint {
                vertex_idx: catalog.whirlpools[endpoints[1].0 as usize].vertex_idx,
                entrance_idx: None,
            },
            true,
            catalog.use_whirlpools.clone(),
        ),
        Connection::ScreenBoundary { endpoints } => (
            ConnectionEndpoint {
                vertex_idx: catalog.screen_boundaries[endpoints[0].0 as usize].vertex_idx,
                entrance_idx: None,
            },
            ConnectionEndpoint {
                vertex_idx: catalog.screen_boundaries[endpoints[1].0 as usize].vertex_idx,
                entrance_idx: None,
            },
            true,
            Requirement::Free,
        ),
    };
    // Only direct arrivals can start a comeInNormally strat. Duplicate the entry
    // edge so it retains the same door, drop, recoil, and Mirror requirements.
    let arrival = if matches!(connection, Connection::Entrance { .. }) {
        catalog.event_entries.iter().find(|entry| {
            matches!(
                catalog.get_transition_state(entry.event_idx),
                TransitionState::ComeInNormally
            ) && second.match_event(catalog, entry)
        })
    } else {
        None
    };
    let mut add = |edge: Edge| {
        if let Some(entry) = arrival
            && edge.to_vertex_idx == second.vertex_idx
        {
            add(Edge {
                to_vertex_idx: entry.vertex_idx,
                ..edge.clone()
            });
        }
        add(edge);
    };
    let reverse_requirement = match connection {
        Connection::Whirlpool { .. } => requirement.clone(),
        Connection::Entrance {
            kind: EntranceKind::Door,
            ..
        } => {
            let world = catalog.vertex_metadata(first.vertex_idx).world.unwrap();
            Requirement::make_and(vec![
                Requirement::LoseFollowers(FollowerMask::make([Follower::Blind])),
                Requirement::ResetForm {
                    world,
                    only_with_pearl: world != BUNNY_WORLD,
                },
            ])
        }
        _ => Requirement::Free,
    };
    let directions = [
        (first, second, requirement),
        (second, first, reverse_requirement),
    ];
    for (direction, (from, to, requirement)) in directions.into_iter().enumerate() {
        if direction == 1 && !bidirectional {
            continue;
        }
        add(Edge {
            from_vertex_idx: from.vertex_idx,
            to_vertex_idx: to.vertex_idx,
            requirement: requirement.clone(),
            effects: Box::new([]),
        });
        if !matches!(
            connection,
            Connection::Entrance { .. }
                | Connection::ScreenBoundary { .. }
                | Connection::MapBoundary { .. }
        ) {
            continue;
        }
        for exit in &catalog.event_exits {
            if !from.match_event(catalog, exit) {
                continue;
            }
            let state = catalog.get_transition_state(exit.event_idx);
            match (state, connection) {
                (TransitionState::Event(_), Connection::Entrance { .. })
                | (
                    TransitionState::Overhead(_),
                    Connection::ScreenBoundary { .. } | Connection::MapBoundary { .. },
                ) => {}
                (TransitionState::Recoil, Connection::Entrance { .. }) => {
                    let room = catalog.room(catalog.vertex(to.vertex_idx).room_idx);
                    let node = room.node(catalog.vertex_metadata(to.vertex_idx).node_idx);
                    let mut requirements = vec![requirement.clone()];
                    if node.recoil_superbunny {
                        requirements.push(catalog.enter_with_recoil.clone());
                    }
                    add(Edge {
                        from_vertex_idx: exit.vertex_idx,
                        to_vertex_idx: to.vertex_idx,
                        requirement: Requirement::make_and(requirements),
                        effects: Box::new([]),
                    });
                    continue;
                }
                (
                    TransitionState::LeaveNormally,
                    Connection::ScreenBoundary { .. } | Connection::MapBoundary { .. },
                ) => {
                    add(Edge {
                        from_vertex_idx: exit.vertex_idx,
                        to_vertex_idx: to.vertex_idx,
                        requirement: requirement.clone(),
                        effects: Box::new([]),
                    });
                    continue;
                }
                _ => continue,
            }
            for entry in &catalog.event_entries {
                let compatible = exit.event_idx == entry.event_idx
                    || matches!(
                        (state, catalog.get_transition_state(entry.event_idx)),
                        (
                            TransitionState::Overhead(OverheadClass::Class3),
                            TransitionState::Overhead(OverheadClass::Class1)
                        )
                    );
                if compatible && to.match_event(catalog, entry) {
                    add(Edge {
                        from_vertex_idx: exit.vertex_idx,
                        to_vertex_idx: entry.vertex_idx,
                        requirement: requirement.clone(),
                        effects: Box::new([]),
                    });
                }
            }
        }
    }
}
