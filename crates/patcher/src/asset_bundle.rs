use crate::import::{OverworldAreaAssets, OverworldSpriteVariant};
use anyhow::{Result, ensure};
use common_types::{PcAddr, SnesAddr};
use patch_catalog::PatchSymbols;
use retiling_catalog::Sprite;
use std::collections::BTreeMap;

const BANK_SIZE: usize = 0x8000;
pub const DYNAMIC_TILE_GROUP_COUNT: usize = 22;
pub const CREDITS_COOL_BACKGROUND_KEY: usize = 0xff;
pub const CREDITS_FIRST_KEY: usize = 0xa0;
pub const SPRITE_SEED_KEY: usize = 0xfe;
const DATA_SIZE: usize = 48 * BANK_SIZE;
/// The last game state before Agahnim is defeated.
const STATE_BEFORE_AGAHNIM: u8 = 2;
// One unit is one 32-byte 4bpp tile; charge one unit per eight palette colors.
const GRAPHICS_ROW_UNITS: usize = 16;

type InternedSequence = (SnesAddr, Vec<SnesAddr>, Vec<(u8, SnesAddr)>);

pub struct AssetBundle {
    pub pointer_table_start: PcAddr,
    pub data_start: PcAddr,
    pub pointer_table: Vec<u8>,
    pub data: Vec<u8>,
}

pub struct DynamicTileEntry {
    pub source: u16,
    pub x_offset: i8,
    pub y_offset: i8,
    pub width: u8,
    pub height: u8,
    pub before: Vec<u16>,
    pub after_frames: Vec<Vec<u16>>,
}

pub struct CompiledCutscene {
    pub trigger: u8,
    pub script: Vec<u8>,
}

pub struct CompiledOverworldOverlay {
    pub areas: Vec<u8>,
    pub writes: Vec<(u16, u16)>,
}

#[derive(Clone)]
pub struct Crossing {
    pub source: u8,
    pub destination: u8,
    pub frames: u8,
    pub transfers: Vec<Transfer>,
}

#[derive(Clone, Copy)]
pub struct Transfer {
    pub slot: usize,
    pub first: u8,
    pub last: u8,
}

struct Region {
    start: PcAddr,
    limit: usize,
    next: usize,
    bytes: Vec<u8>,
    addresses: BTreeMap<Vec<u8>, SnesAddr>,
}

impl Region {
    fn new(start: PcAddr, limit: usize) -> Self {
        Self {
            start,
            limit,
            next: 0,
            bytes: Vec::new(),
            addresses: BTreeMap::new(),
        }
    }

    fn intern(&mut self, bytes: &[u8]) -> Result<SnesAddr> {
        if let Some(&address) = self.addresses.get(bytes) {
            return Ok(address);
        }

        let mut offset = self.next;
        if offset % BANK_SIZE + bytes.len() > BANK_SIZE {
            offset = offset.next_multiple_of(BANK_SIZE);
        }
        ensure!(
            offset + bytes.len() <= self.limit,
            "generated asset region overflow"
        );
        self.bytes.resize(offset, 0);
        self.bytes.extend_from_slice(bytes);
        self.next = offset + bytes.len();

        let address = (self.start + u32::try_from(offset)?).to_snes();
        self.addresses.insert(bytes.to_vec(), address);
        Ok(address)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    areas: &[OverworldAreaAssets],
    credits_overworld: &[(u8, OverworldAreaAssets)],
    credits_cool_background: &OverworldAreaAssets,
    sprite_seed: &OverworldSpriteVariant,
    dynamic_tile_groups: &[Vec<DynamicTileEntry>],
    cutscenes: &[CompiledCutscene],
    overworld_overlays: &[CompiledOverworldOverlay],
    crossings: &[Vec<Crossing>],
    symbols: &PatchSymbols,
) -> Result<AssetBundle> {
    let mut data = Region::new(symbols.overworld_asset_data.to_pc(), DATA_SIZE);
    let mut empty_record = [0; 32];
    empty_record[24] = 0xff;
    let empty_record = data.intern(&empty_record)?;
    let empty_variants = intern_variant_list(&mut data, &[(0xff, empty_record)])?;
    let mut keys = vec![empty_variants; 256];

    for (area_key, area) in areas.iter().enumerate() {
        let mut variants = Vec::with_capacity(area.sprite_variants.len());
        let crossings = &crossings[area_key];
        for variant in &area.sprite_variants {
            let max_state = variant.max_game_state;
            let last_state = variants.last().map(|&(state, _)| state);
            if max_state <= STATE_BEFORE_AGAHNIM
                || (last_state != Some(STATE_BEFORE_AGAHNIM)
                    && area.sprites != area.sprites_after_agahnim)
            {
                let record = intern_record(&mut data, area, variant, &area.sprites, crossings)?;
                variants.push((max_state.min(STATE_BEFORE_AGAHNIM), record));
            }
            if max_state > STATE_BEFORE_AGAHNIM {
                let sprites = &area.sprites_after_agahnim;
                let record = intern_record(&mut data, area, variant, sprites, crossings)?;
                variants.push((max_state, record));
            }
        }
        keys[area_key] = intern_variant_list(&mut data, &variants)?;
    }

    for (scene, assets) in credits_overworld {
        let variant = &assets.sprite_variants[0];
        let record = intern_record(&mut data, assets, variant, &[], &[])?;
        keys[CREDITS_FIRST_KEY + usize::from(*scene)] =
            intern_variant_list(&mut data, &[(0xff, record)])?;
    }

    let cool_variant = &credits_cool_background.sprite_variants[0];
    let cool_record = intern_record(&mut data, credits_cool_background, cool_variant, &[], &[])?;
    keys[CREDITS_COOL_BACKGROUND_KEY] = intern_variant_list(&mut data, &[(0xff, cool_record)])?;

    let seed_sequence = intern_character_sequence(&mut data, &sprite_seed.character_rows)?;
    let mut seed_record = [0; 32];
    seed_record[..3].copy_from_slice(&seed_sequence.to_le_bytes());
    seed_record[24] = 0xff;
    let seed_record = data.intern(&seed_record)?;
    keys[SPRITE_SEED_KEY] = intern_variant_list(&mut data, &[(0xff, seed_record)])?;

    let pointer_table_start = symbols.overworld_area_record_variant_pointers.to_pc();
    let dynamic_tile_offset =
        (symbols.dynamic_tile_group_pointers.to_pc() - pointer_table_start) as usize;
    let cutscene_offset = (symbols.cutscene_pointers.to_pc() - pointer_table_start) as usize;
    let overlay_offset =
        (symbols.overworld_overlay_pointers.to_pc() - pointer_table_start) as usize;
    let mut pointer_table = vec![0; overlay_offset + 0x80 * 3];
    for (key, variants) in keys.into_iter().enumerate() {
        let offset = key * 3;
        pointer_table[offset..offset + 3].copy_from_slice(&variants.to_le_bytes());
    }
    for (group_index, group) in dynamic_tile_groups.iter().enumerate() {
        if group.is_empty() {
            continue;
        }
        let mut bytes = Vec::with_capacity(1 + group.len() * 7);
        bytes.push(u8::try_from(group.len())?);
        for entry in group {
            let mut descriptor = Vec::new();
            descriptor.push(entry.width);
            descriptor.push(entry.height);
            descriptor.push(u8::try_from(entry.after_frames.len())?);
            for &id in &entry.before {
                descriptor.extend_from_slice(&id.to_le_bytes());
            }
            for frame in &entry.after_frames {
                for &id in frame {
                    descriptor.extend_from_slice(&id.to_le_bytes());
                }
            }

            bytes.extend_from_slice(&entry.source.to_le_bytes());
            bytes.push(entry.x_offset.to_le_bytes()[0]);
            bytes.push(entry.y_offset.to_le_bytes()[0]);
            bytes.extend_from_slice(&data.intern(&descriptor)?.to_le_bytes());
        }
        let offset = dynamic_tile_offset + group_index * 3;
        pointer_table[offset..offset + 3].copy_from_slice(&data.intern(&bytes)?.to_le_bytes());
    }
    for cutscene in cutscenes {
        let script = data.intern(&cutscene.script)?;
        let offset = cutscene_offset + (usize::from(cutscene.trigger) - 1) * 3;
        pointer_table[offset..offset + 3].copy_from_slice(&script.to_le_bytes());
    }

    for overlay in overworld_overlays {
        let mut persistent = Vec::with_capacity(1 + overlay.writes.len() * 4);
        persistent.push(u8::try_from(overlay.writes.len())?);
        for &(map16_offset, map16_id) in &overlay.writes {
            persistent.extend_from_slice(&map16_offset.to_le_bytes());
            persistent.extend_from_slice(&map16_id.to_le_bytes());
        }
        let persistent = data.intern(&persistent)?;
        for &area in &overlay.areas {
            let offset = overlay_offset + usize::from(area) * 3;
            pointer_table[offset..offset + 3].copy_from_slice(&persistent.to_le_bytes());
        }
    }

    Ok(AssetBundle {
        pointer_table_start,
        data_start: data.start,
        pointer_table,
        data: data.bytes,
    })
}

fn intern_variant_list(data: &mut Region, variants: &[(u8, SnesAddr)]) -> Result<SnesAddr> {
    let mut bytes = Vec::with_capacity(variants.len() * 4);
    for &(max_state, record) in variants {
        bytes.push(max_state);
        bytes.extend_from_slice(&record.to_le_bytes());
    }
    data.intern(&bytes)
}

fn intern_record(
    data: &mut Region,
    assets: &OverworldAreaAssets,
    sprite_variant: &OverworldSpriteVariant,
    sprites: &[Sprite],
    crossings: &[Crossing],
) -> Result<SnesAddr> {
    let (sequence, palette_sources, character_sources) =
        intern_full_sequence(data, assets, sprite_variant)?;
    let mut record = vec![0; 38];
    record[..3].copy_from_slice(&sequence.to_le_bytes());
    if !assets.animation_tracks.is_empty() {
        let animations = intern_animation_tracks(data, &assets.animation_tracks)?;
        record[15..18].copy_from_slice(&animations.to_le_bytes());
    }
    if !assets.entrances.is_empty() {
        let mut entrances = Vec::with_capacity(1 + assets.entrances.len() * 4);
        entrances.push(u8::try_from(assets.entrances.len())?);
        for entrance in &assets.entrances {
            entrances.extend_from_slice(&entrance.map16_offset.to_le_bytes());
            entrances.push(entrance.entrance_id);
            entrances.push(if entrance.allows_frog_dwarf { 1 } else { 0 });
        }
        record[18..21].copy_from_slice(&data.intern(&entrances)?.to_le_bytes());
    }
    if !assets.pit_entrances.is_empty() {
        let mut entrances = Vec::with_capacity(1 + assets.pit_entrances.len() * 3);
        entrances.push(u8::try_from(assets.pit_entrances.len())?);
        for entrance in &assets.pit_entrances {
            entrances.extend_from_slice(&entrance.map16_offset.to_le_bytes());
            entrances.push(entrance.entrance_id);
        }
        record[21..24].copy_from_slice(&data.intern(&entrances)?.to_le_bytes());
    }
    if !assets.special_transitions.is_empty() {
        let mut transitions = Vec::with_capacity(1 + assets.special_transitions.len() * 5);
        transitions.push(u8::try_from(assets.special_transitions.len())?);
        for transition in &assets.special_transitions {
            transitions.extend_from_slice(&transition.map16_offset.to_le_bytes());
            transitions.extend_from_slice(&transition.special_area.to_le_bytes());
            transitions.push(transition.direction);
        }
        record[29..32].copy_from_slice(&data.intern(&transitions)?.to_le_bytes());
    }
    let mut secrets = Vec::with_capacity(assets.secrets.len() * 3 + 2);
    for secret in &assets.secrets {
        secrets.extend_from_slice(&secret.get_map16_offset().to_le_bytes());
        secrets.push(secret.kind as u8);
    }
    secrets.extend_from_slice(&[0xff, 0xff]);
    record[32..35].copy_from_slice(&data.intern(&secrets)?.to_le_bytes());
    let mut sprite_list = Vec::with_capacity(sprites.len() * 3 + 2);
    for sprite in sprites {
        sprite_list.extend_from_slice(&sprite.get_map_index().to_le_bytes());
        sprite_list.push(sprite.kind as u8);
    }
    sprite_list.extend_from_slice(&[0xff, 0xff]);
    record[35..38].copy_from_slice(&data.intern(&sprite_list)?.to_le_bytes());
    record[24] = assets.background.layering;
    record[25] = assets.background.camera_follow_x.to_le_bytes()[0];
    record[26] = assets.background.camera_drift_x.to_le_bytes()[0];
    record[27] = assets.background.camera_follow_y.to_le_bytes()[0];
    record[28] = assets.background.camera_drift_y.to_le_bytes()[0];

    let mut transition_palettes = Vec::new();
    for range in &assets.transition_palette_ranges {
        let mut start = usize::from(range.start_color);
        let end = start + usize::from(range.color_count);
        while start < end {
            let row = start / 16 - 2;
            let row_offset = start % 16;
            let color_count = (16 - row_offset).min(end - start);
            transition_palettes.push((
                palette_sources[row] + u32::try_from(row_offset * 2)?,
                u8::try_from(start)?,
                u8::try_from(color_count)?,
            ));
            start += color_count;
        }
    }
    let mut lookup = Vec::new();
    for crossing in crossings {
        let schedule = intern_schedule(
            data,
            crossing,
            &transition_palettes,
            &character_sources,
            assets.character_rows.len(),
        )?;
        lookup.push(crossing.source);
        lookup.extend_from_slice(&schedule.to_le_bytes());
    }
    lookup.push(0xff);
    record[3..6].copy_from_slice(&data.intern(&lookup)?.to_le_bytes());
    data.intern(&record)
}

fn intern_animation_tracks(
    data: &mut Region,
    tracks: &[crate::import::OverworldAnimationTrack],
) -> Result<SnesAddr> {
    let mut list = Vec::new();
    for track in tracks {
        let frame_count = u8::try_from(track.frames.len())?;
        let (initial_frame, initial_countdown) = get_initial_animation_state(track);
        let mut definition = vec![
            frame_count,
            track.frame_hold,
            u8::try_from(initial_frame)?,
            initial_countdown,
        ];
        for frame in &track.frames {
            let mut batch = vec![0];
            for (&destination, row) in track.destination_rows.iter().zip(frame) {
                descriptor(&mut batch, data.intern(row)?, destination);
            }
            batch.push(0);
            bank_first_pointer(&mut definition, data.intern(&batch)?);
        }
        bank_first_pointer(&mut list, data.intern(&definition)?);
    }
    list.push(0);
    data.intern(&list)
}

fn get_initial_animation_state(track: &crate::import::OverworldAnimationTrack) -> (usize, u8) {
    let phase = track.phase_offset % (track.frames.len() * usize::from(track.frame_hold));
    (
        phase / usize::from(track.frame_hold),
        track.frame_hold - (phase % usize::from(track.frame_hold)) as u8,
    )
}

// One unit is the DMA time of one 32-byte character. A partial-row
// descriptor costs up to three more units in setup. Reserve the rest of
// VBlank for BG edges, OAM, CGRAM and the main NMI path.
const SCROLL_BUDGET: usize = 108;
const SETUP: usize = 3;

fn write_run(batch: &mut Vec<u8>, characters: &[(u8, SnesAddr)], slot: usize, len: usize) {
    let (row, source) = characters[slot / 16];
    if len == 16 {
        descriptor(batch, source, row);
    } else {
        descriptor(batch, source + ((slot % 16) * 32) as u32, row | 0x80);
        batch.push((slot % 16 * 16) as u8);
        batch.extend_from_slice(&((len * 32) as u16).to_le_bytes());
    }
}

fn intern_schedule(
    data: &mut Region,
    crossing: &Crossing,
    palettes: &[(SnesAddr, u8, u8)],
    characters: &[(u8, SnesAddr)],
    bg_rows: usize,
) -> Result<SnesAddr> {
    let mut schedule = Vec::new();
    let mut pending = crossing.transfers.clone();
    let mut sprites = characters[bg_rows..].iter();

    // Bridge short gaps between mandatory seam transfers when the intervening
    // writes are already safe and cost less than a second descriptor.
    let mut start = 0;
    for i in 0..pending.len() {
        let t = pending[i];
        if t.last != 0 {
            continue;
        }
        if start > 0 && i - start < SETUP {
            let previous = pending[start - 1].slot;
            if previous / 16 == t.slot / 16
                && t.slot - previous == i - start + 1
                && pending[start..i].iter().all(|gap| gap.first == 0)
            {
                for gap in &mut pending[start..i] {
                    gap.last = 0;
                }
            }
        }
        start = i + 1;
    }

    // At the first deadline all mandatory transfers are already eligible.
    // Each contiguous run within a ROM row needs at least one descriptor.
    // Only the excess over one complete VBlank may use preparation time.
    let mut required = 0;
    let mut next_slot = None;
    for t in &pending {
        if t.last != 0 {
            continue;
        }
        if t.slot % 16 == 0 || next_slot != Some(t.slot) {
            required += SETUP;
        }
        required += 1;
        next_slot = Some(t.slot + 1);
    }
    let mut pre = vec![0];
    let mut pre_cost = 0;
    while required > SCROLL_BUDGET {
        let i = pending.iter().position(|t| t.last == 0).unwrap();
        let slot = pending[i].slot;
        let mut len = 1;
        while i + len < pending.len()
            && slot % 16 + len < 16
            && pending[i + len].last == 0
            && pending[i + len].slot == slot + len
        {
            len += 1;
        }
        write_run(&mut pre, characters, slot, len);
        pending.drain(i..i + len);
        required -= len + SETUP;
        pre_cost += len + SETUP;
    }
    if pre.len() > 1 {
        ensure!(
            pre_cost <= SCROLL_BUDGET,
            "preparation budget exceeded for {:#04x} to {:#04x}",
            crossing.source,
            crossing.destination
        );
        pre.push(0);
        bank_first_pointer(&mut schedule, data.intern(&pre)?);
    } else {
        schedule.push(0);
    }
    for frame in 0..crossing.frames {
        let mut batch = Vec::new();
        let mut budget = SCROLL_BUDGET;
        if frame == 0 {
            for &(source, start, count) in palettes {
                palette_descriptor(&mut batch, source, start, count);
            }
        }
        batch.push(0);
        // Select the earliest deadline among released tiles. Stop a run at
        // a ROM row boundary, a later deadline or the frame budget.
        while budget > SETUP {
            let mut next = None;
            let mut due = u8::MAX;
            for (i, t) in pending.iter().enumerate() {
                if t.first <= frame && t.last < due {
                    next = Some(i);
                    due = t.last;
                }
            }
            let Some(i) = next else { break };
            let slot = pending[i].slot;
            let mut len = 1;
            while len + SETUP < budget && slot % 16 + len < 16 && i + len < pending.len() {
                let t = pending[i + len];
                if t.first > frame || t.last != due || t.slot != slot + len {
                    break;
                }
                len += 1;
            }
            write_run(&mut batch, characters, slot, len);
            budget -= len + SETUP;
            pending.drain(i..i + len);
        }
        ensure!(
            !pending.iter().any(|t| t.last <= frame),
            "missed character deadline for {:#04x} to {:#04x} on frame {frame}",
            crossing.source,
            crossing.destination
        );
        while budget >= GRAPHICS_ROW_UNITS + SETUP {
            let Some(&(row, source)) = sprites.next() else {
                break;
            };
            descriptor(&mut batch, source, row);
            budget -= GRAPHICS_ROW_UNITS + SETUP;
        }
        if batch.len() > 1 {
            batch.push(0);
            schedule.push(frame);
            bank_first_pointer(&mut schedule, data.intern(&batch)?);
        }
    }
    ensure!(
        pending.is_empty() && sprites.next().is_none(),
        "incomplete crossing from {}",
        crossing.source
    );
    schedule.push(0xff);
    data.intern(&schedule)
}

fn intern_full_sequence(
    data: &mut Region,
    assets: &OverworldAreaAssets,
    sprite_variant: &OverworldSpriteVariant,
) -> Result<InternedSequence> {
    let palette_sources = assets
        .palette_rows
        .iter()
        .map(|row| data.intern(row))
        .collect::<Result<Vec<_>>>()?;
    let mut character_rows = assets.character_rows.clone();
    for track in &assets.animation_tracks {
        let (frame, _) = get_initial_animation_state(track);
        for (&destination, row) in track.destination_rows.iter().zip(&track.frames[frame]) {
            character_rows[usize::from(destination)] = *row;
        }
    }
    let mut character_sources = character_rows
        .iter()
        .enumerate()
        .map(|(destination, row)| Ok((u8::try_from(destination)?, data.intern(row)?)))
        .collect::<Result<Vec<_>>>()?;
    character_sources.extend(
        sprite_variant
            .character_rows
            .iter()
            .map(|(destination, row)| Ok((*destination, data.intern(row)?)))
            .collect::<Result<Vec<_>>>()?,
    );

    let mut sequence = Vec::new();
    for (batch_index, rows) in character_sources.chunks(8).enumerate() {
        let mut batch = Vec::new();
        if batch_index == 0 {
            for (row, &source) in palette_sources.iter().enumerate() {
                palette_descriptor(&mut batch, source, u8::try_from((row + 2) * 16)?, 16);
            }
        }
        batch.push(0);
        for &(destination, source) in rows {
            descriptor(&mut batch, source, destination);
        }
        batch.push(0);
        bank_first_pointer(&mut sequence, data.intern(&batch)?);
    }
    sequence.push(0);
    Ok((data.intern(&sequence)?, palette_sources, character_sources))
}

fn intern_character_sequence(data: &mut Region, rows: &[(u8, [u8; 512])]) -> Result<SnesAddr> {
    let sources = rows
        .iter()
        .map(|(destination, row)| Ok((*destination, data.intern(row)?)))
        .collect::<Result<Vec<_>>>()?;
    let mut sequence = Vec::new();
    for rows in sources.chunks(8) {
        let mut batch = vec![0];
        for &(destination, source) in rows {
            descriptor(&mut batch, source, destination);
        }
        batch.push(0);
        bank_first_pointer(&mut sequence, data.intern(&batch)?);
    }
    sequence.push(0);
    data.intern(&sequence)
}

fn descriptor(output: &mut Vec<u8>, source: SnesAddr, destination: u8) {
    bank_first_pointer(output, source);
    output.push(destination);
}

fn palette_descriptor(output: &mut Vec<u8>, source: SnesAddr, start_color: u8, color_count: u8) {
    descriptor(output, source, start_color);
    output.push(color_count);
}

fn bank_first_pointer(output: &mut Vec<u8>, address: SnesAddr) {
    let [low, high, bank] = address.to_le_bytes();
    output.extend_from_slice(&[bank, low, high]);
}
