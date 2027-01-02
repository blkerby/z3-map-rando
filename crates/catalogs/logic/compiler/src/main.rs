//! Build the logic catalog. Bazel runs this with paths relative to the action's directory.

mod connections;
mod requirements;
mod rooms;

use anyhow::{Context, Result, bail};
use logic_catalog::*;
use requirements::{Compiler, RequirementContext};
use source_data::items;
use source_data::z3_json_data::{self, collect_source_files, read_source};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{BufWriter, Write},
    path::Path,
};

#[derive(Default)]
struct RoomIndices {
    dungeon_idx: Option<DungeonIndex>,
    vertices: BTreeMap<(u32, Option<World>), VertexIndex>,
    entrances: BTreeMap<(u32, World), EntranceIndex>,
    teleports: BTreeMap<(u32, World), TeleportIndex>,
    whirlpools: BTreeMap<(u32, World), WhirlpoolIndex>,
    items: BTreeMap<u32, Effect>,
    doors: BTreeMap<u32, DoorIndex>,
    obstacles: BTreeMap<String, ObstacleIndex>,
    notables: BTreeMap<String, NotableIndex>,
}

fn collect_techs(
    techs: Vec<z3_json_data::Tech>,
    catalog: &mut LogicCatalog,
    compiler: &mut Compiler,
) {
    for mut tech in techs {
        let extensions = std::mem::take(&mut tech.extension_techs);
        let tech_idx = TechIndex(catalog.techs.len() as u32);
        let mut tiers = Vec::new();
        for tier in &tech.tiers {
            tiers.push(ProficiencyTier { value: tier.value });
        }
        catalog.techs.push(TechDefinition {
            tech_id: tech.id,
            name: tech.name.clone(),
            tiers,
        });
        compiler.techs.insert(tech.name.clone(), (tech_idx, tech));
        collect_techs(extensions, catalog, compiler);
    }
}

/// Compile z3-json-data and write the encoded logic catalog.
fn build_catalog(
    source_directory: &Path,
    item_records: &Path,
    paired_keys: &Path,
    output_catalog: &Path,
    compression_level: i32,
    strict_strat_ids: bool,
) -> Result<()> {
    let mut catalog = LogicCatalog {
        vertices: Vec::new(),
        vertex_metadata: Vec::new(),
        edges: Vec::new(),
        edge_metadata: Vec::new(),
        item_locations: Vec::new(),
        simple_keys: Vec::new(),
        big_key_friendly_sub_areas: BTreeMap::new(),
        key_friendly_sub_areas: BTreeMap::new(),
        key_bad_sub_areas: BTreeMap::new(),
        start_vertex_idx: VertexIndex(0),
        rooms: Vec::new(),
        dungeons: Vec::new(),
        items: Vec::new(),
        item_tiers: BTreeMap::new(),
        techs: Vec::new(),
        notables: Vec::new(),
        flags: Vec::new(),
        doors: Vec::new(),
        events: Vec::new(),
        entrances: Vec::new(),
        screen_boundaries: Vec::new(),
        teleports: Vec::new(),
        whirlpools: Vec::new(),
        flute_spots: Vec::new(),
        flute_hub_vertex_idx: VertexIndex(0),
        fall_to_lower_floor: Requirement::Free,
        use_whirlpools: Requirement::Free,
        fake_flute: Requirement::Free,
        enter_with_recoil: Requirement::Free,
        enter_with_mirror: Requirement::Free,
        vanilla_connections: Vec::new(),
        event_entries: Vec::new(),
        event_exits: Vec::new(),
        vertex_paths: Vec::new(),
    };
    let compiler = load_definitions(source_directory, item_records, &mut catalog)?;
    let context = RequirementContext {
        room: &RoomIndices::default(),
        strat_destination_world: None,
    };
    catalog.fall_to_lower_floor = compiler.compile_named_requirement("h_fallToLowerFloor", context);
    catalog.use_whirlpools = compiler.compile_named_requirement("canUseWhirlpools", context);
    // Landing clears the temporary Bunny state but not the Bunny flag, as falling does.
    catalog.fake_flute = Requirement::make_and(vec![
        compiler.compile_named_requirement("canFakeFlute", context),
        Requirement::UseBluePotion,
        catalog.fall_to_lower_floor.clone(),
    ]);
    // Without the techs, the entrance behaves normally.
    catalog.enter_with_recoil = Requirement::make_or(vec![
        Requirement::Free,
        Requirement::make_and(vec![
            compiler.compile_named_requirement("canRecoilSuperbunny", context),
            compiler.compile_named_requirement("bunnyToSuperbunny", context),
        ]),
    ]);
    catalog.enter_with_mirror = Requirement::make_and(vec![
        compiler.compile_named_requirement("canMirrorSuperbunny", context),
        compiler.compile_named_requirement("bunnyToSuperbunny", context),
    ]);
    let enter_dark_world = Requirement::make_or(vec![
        Requirement::Item(UniqueItem::MoonPearl),
        compiler.compile_named_requirement("canEnterDarkWorldPearlless", context),
    ]);
    let room_indices = rooms::compile_rooms(
        source_directory,
        &mut catalog,
        &compiler,
        &enter_dark_world,
        strict_strat_ids,
    )?;
    let mut simple_doors = BTreeMap::new();
    for dungeon in items::read_paired_keys(paired_keys)? {
        if let Some(areas) = dungeon.big_key_friendly_sub_areas {
            catalog
                .big_key_friendly_sub_areas
                .insert(dungeon.room_id, areas);
        }
        for (slot, key) in dungeon.keys.into_iter().enumerate() {
            let door = common_types::DoorId {
                room_id: dungeon.room_id,
                door_id: key.door_id,
            };
            for catalog_door in &mut catalog.doors {
                if catalog_door.door_id == door.door_id
                    && catalog.rooms[catalog_door.room_idx.0 as usize].room_id == Some(door.room_id)
                {
                    catalog_door.key_number = Some(slot as u8 + 1);
                }
            }
            let pickup = ItemLocationId {
                room_id: door.room_id,
                item_id: key.simple_item_id,
            };
            if let Some(bad) = key.bad_sub_areas {
                if let Some(friendly) = &key.friendly_sub_areas {
                    for area in &bad {
                        anyhow::ensure!(
                            !friendly.contains(area),
                            "subarea {area:?} of door {door:?} appears in both friendly_sub_areas and bad_sub_areas"
                        );
                    }
                }
                catalog.key_bad_sub_areas.insert(door, bad);
            }
            if let Some(sub_areas) = key.friendly_sub_areas {
                for location in &catalog.item_locations {
                    if location.id == pickup {
                        anyhow::ensure!(
                            location
                                .sub_area
                                .as_ref()
                                .is_some_and(|area| sub_areas.contains(area)),
                            "subarea {:?} of Fixed pickup {pickup:?} for door {door:?} is not in its friendly_sub_areas",
                            location.sub_area
                        );
                    }
                }
                catalog.key_friendly_sub_areas.insert(door, sub_areas);
            }
            anyhow::ensure!(
                simple_doors.insert(pickup, door).is_none(),
                "duplicate Fixed key pickup {pickup:?}"
            );
        }
    }
    for (index, location) in catalog.item_locations.iter().enumerate() {
        if catalog.item(location.vanilla_item_idx).item == Some(ItemKind::SmallKey) {
            let door = simple_doors
                .remove(&location.id)
                .with_context(|| format!("no Fixed key pairing for {}", location.name))?;
            catalog
                .simple_keys
                .push((ItemLocationIndex(index as u32), door));
        }
    }
    anyhow::ensure!(
        simple_doors.is_empty(),
        "unexpected Fixed key pickups: {:?}",
        simple_doors.keys()
    );
    connections::build_connections(
        source_directory,
        &room_indices,
        &mut catalog,
        &enter_dark_world,
    )?;
    let interior_worlds = catalog.resolve_interior_worlds(&catalog.vanilla_connections);
    for location in &mut catalog.item_locations {
        let vertex_idx = location.vertex_idx.0 as usize;
        location.world = if items::DARK_WORLD_QUEST_LOCATIONS.contains(&location.id) {
            World::Dark
        } else {
            catalog.vertex_metadata[vertex_idx]
                .world
                .or(interior_worlds[catalog.vertices[vertex_idx].room_idx.0 as usize])
                .with_context(|| format!("no world for {}", location.name))?
        };
    }
    build_flute_travel(&mut catalog, &compiler);
    write_catalog(&catalog, output_catalog, compression_level)
}

fn build_flute_travel(catalog: &mut LogicCatalog, compiler: &Compiler) {
    let room_idx = RoomIndex(catalog.rooms.len() as u32);
    catalog.rooms.push(Room {
        room_id: None,
        name: "Flute travel".to_owned(),
        dark_world_name: None,
        edge_segments: std::array::from_fn(|_| Vec::new()),
        kind: RoomKind::FluteHub,
        dungeon_idx: None,
        position: None,
        size: None,
        obstacles: Vec::new(),
        nodes: vec![NodeMetadata {
            node_id: 0,
            name: "Flute hub".to_owned(),
            node_type: None,
            recoil_superbunny: false,
        }],
        strats: Vec::new(),
    });
    catalog.flute_hub_vertex_idx = VertexIndex(catalog.vertices.len() as u32);
    catalog.vertices.push(Vertex { room_idx });
    catalog.vertex_metadata.push(VertexMetadata {
        node_idx: NodeIndex(0),
        world: None,
        origin: VertexOrigin::Node,
    });

    // The form resets on departure because Fake Flute, which shares the hub, does not reset it.
    let departure = Requirement::make_and(vec![
        Requirement::FakeWorld(false),
        compiler.compile_named_requirement(
            "OcarinaActive",
            RequirementContext {
                room: &RoomIndices::default(),
                strat_destination_world: None,
            },
        ),
        Requirement::ResetForm {
            world: World::Light,
            only_with_pearl: false,
        },
    ]);
    for (index, vertex) in catalog.vertices.iter().enumerate() {
        let vertex_idx = VertexIndex(index as u32);
        let metadata = catalog.vertex_metadata(vertex_idx);
        if catalog.room(vertex.room_idx).kind != RoomKind::Overworld
            || metadata.world != Some(World::Light)
            || !matches!(metadata.origin, VertexOrigin::Node)
        {
            continue;
        }
        catalog.edges.push(Edge {
            from_vertex_idx: vertex_idx,
            to_vertex_idx: catalog.flute_hub_vertex_idx,
            requirement: departure.clone(),
            effects: Box::new([]),
        });
        catalog.edge_metadata.push(EdgeMetadata {
            origin: EdgeOrigin::ImplicitFlute,
        });
    }
    for spot in &catalog.flute_spots {
        catalog.edges.push(Edge {
            from_vertex_idx: catalog.flute_hub_vertex_idx,
            to_vertex_idx: spot.vertex_idx,
            requirement: Requirement::Free,
            effects: Box::new([]),
        });
        catalog.edge_metadata.push(EdgeMetadata {
            origin: EdgeOrigin::ImplicitFlute,
        });
    }
}

fn load_definitions(
    source_directory: &Path,
    item_records: &Path,
    catalog: &mut LogicCatalog,
) -> Result<Compiler> {
    let mut randomizer_items = BTreeMap::new();
    for record in items::read_item_records(item_records)? {
        let item = record.name;
        if let Some(tier) = record.tier {
            catalog.item_tiers.insert(item, tier);
        }
        if let Some(name) = record.upstream_name {
            randomizer_items.insert(name, item);
        }
        for name in record.other_names {
            randomizer_items.insert(name, item);
        }
    }
    let mut compiler = Compiler {
        items: BTreeMap::new(),
        item_use: BTreeMap::new(),
        flags: BTreeMap::new(),
        helpers: BTreeMap::new(),
        techs: BTreeMap::new(),
        damage: BTreeMap::new(),
    };
    let items: z3_json_data::Items = read_source(&source_directory.join("items.json"))?;
    for category in [
        items.inventory,
        items.refills,
        items.bottle_contents,
        items.currency,
        items.dungeon_items,
        items.dungeon_prizes,
        items.health_upgrades,
        items.non_vanilla,
    ] {
        for item in category.items {
            let item_idx = ItemIndex(catalog.items.len() as u32);
            compiler.items.insert(item.name.clone(), item_idx);
            if !item.requires.is_empty() {
                compiler.item_use.insert(item.name.clone(), item.requires);
            }
            let resolved = randomizer_items.get(&item.name).copied();
            catalog.items.push(ItemDefinition {
                name: item.name,
                item: resolved,
            });
        }
    }
    for name in items.flags.items {
        let flag_idx = FlagIndex(catalog.flags.len() as u32);
        compiler.flags.insert(name.clone(), flag_idx);
        catalog.flags.push(name);
    }
    let helpers: z3_json_data::Helpers = read_source(&source_directory.join("helpers.json"))?;
    for helper in helpers.helpers {
        compiler.helpers.insert(helper.name.clone(), helper);
    }
    let techs: z3_json_data::Techs = read_source(&source_directory.join("tech.json"))?;
    for category in techs.tech_categories {
        collect_techs(category.techs, catalog, &mut compiler);
    }
    let mut enemy_paths = Vec::new();
    collect_source_files(&source_directory.join("enemies"), &mut enemy_paths)?;
    enemy_paths.sort();
    for path in enemy_paths {
        let enemies: z3_json_data::Enemies = read_source(&path)?;
        for enemy in enemies.enemies {
            let damage = [
                enemy.dmg_to_link.green,
                enemy.dmg_to_link.blue,
                enemy.dmg_to_link.red,
            ];
            for name in enemy.names {
                compiler.damage.insert(name, damage);
            }
        }
    }

    Ok(compiler)
}

fn write_catalog(
    catalog: &LogicCatalog,
    output_catalog: &Path,
    compression_level: i32,
) -> Result<()> {
    let mut output = BufWriter::new(fs::File::create(output_catalog)?);
    encode_catalog(catalog, &mut output, compression_level)?;
    output.flush()?;
    let bytes_len = output.get_ref().metadata()?.len();
    eprintln!(
        "Wrote logic catalog to {} ({} bytes)\n  {} rooms, {} vertices, {} edges, {} item locations, {} vanilla connections",
        output_catalog.display(),
        bytes_len,
        catalog.rooms.len(),
        catalog.vertices.len(),
        catalog.edges.len(),
        catalog.item_locations.len(),
        catalog.vanilla_connections.len(),
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [
        source,
        items,
        paired_keys,
        strict_strat_ids,
        compression_level,
        output,
    ] = args.as_slice()
    else {
        bail!(
            "expected z3-json-data, items, paired keys, strict strat IDs, compression level and output"
        );
    };
    build_catalog(
        Path::new(source),
        Path::new(items),
        Path::new(paired_keys),
        Path::new(output),
        compression_level.parse()?,
        strict_strat_ids.parse()?,
    )
}
