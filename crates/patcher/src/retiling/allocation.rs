use super::{TileKey, events::DynamicTileGroup, graphics::Palette};
use crate::asset_bundle::{Crossing, Transfer};
use anyhow::{Result, ensure};
use retiling_catalog::{PaletteId, resolved::ThemeArea};
use seed_data::WorldLayout;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

pub(super) const CHARACTER_CAPACITY: usize = 960;
pub(super) type CharacterSlots = BTreeMap<TileKey, usize>;
pub(super) struct Allocation {
    pub slots: CharacterSlots,
    pub tiles: Vec<BTreeSet<TileKey>>,
    pub crossings: Vec<Vec<Crossing>>,
}

// Distances in characters from west, east, north and south. Independent
// layers and state-dependent replacements may be visible anywhere.
type Distances = [u8; 4];
const ANYWHERE: Distances = [u8::MAX; 4];

fn find_side(layout: &WorldLayout, a: usize, b: usize) -> Option<usize> {
    let room = |id: usize| {
        layout
            .rooms
            .iter()
            .find(|r| usize::from(r.vanilla_map_id) == id % 64)
            .unwrap()
    };
    let left = room(a);
    let right = room(b);
    let (x, y) = (left.position % 8, left.position / 8);
    let (u, v) = (right.position % 8, right.position / 8);
    let [w, h] = left.size;
    let [d, e] = right.size;
    if y < v + e && v < y + h {
        if x + w == u {
            return Some(1);
        }
        if u + d == x {
            return Some(0);
        }
    }
    if x < u + d && u < x + w {
        if y + h == v {
            return Some(3);
        }
        if v + e == y {
            return Some(2);
        }
    }
    None
}

fn include(mask: &mut [u64], id: usize) {
    mask[id / 64] |= 1 << (id % 64);
}

fn merge(mask: &mut [u64], other: &[u64]) {
    for (dst, src) in mask.iter_mut().zip(other) {
        *dst |= src;
    }
}

pub(super) fn allocate_characters(
    areas: &[ThemeArea],
    palettes: &BTreeMap<PaletteId, Palette>,
    pairs: &BTreeSet<(usize, usize)>,
    layout: &WorldLayout,
    dynamic: &[DynamicTileGroup],
) -> Result<Allocation> {
    // Flatten palette-local indices for the placement scan.
    let mut offsets = vec![0; usize::from(*palettes.last_key_value().unwrap().0) + 1];
    let mut keys = Vec::new();
    let mut animations = Vec::new();
    for (&id, p) in palettes {
        offsets[usize::from(id)] = keys.len();
        for a in &p.animated_tile_groups {
            animations.push(keys.len() + a.base_tile);
        }
        for i in 0..p.tiles.len() {
            keys.push((id, i));
        }
    }
    let index = |(p, t): TileKey| offsets[usize::from(p)] + t;
    let mut special = vec![Vec::new(); 0xa0];
    for group in dynamic {
        for variant in &group.variants {
            for &a in variant.areas.as_ref().unwrap() {
                for p in variant.before.iter().flatten() {
                    special[a].push(index((p.palette, p.tile)));
                }
            }
        }
    }
    let mut used = vec![false; keys.len()];
    let mut lists = vec![Vec::new(); 0xa0];
    let mut display = vec![ANYWHERE; keys.len()];
    let mut tiles = Vec::new();
    let mut distances = vec![None; keys.len()];
    for area in areas {
        for (i, p) in area.placements.iter().enumerate() {
            let x = i % area.width;
            let y = i / area.width;
            let ds = distances[index((p.palette, p.tile))].get_or_insert(ANYWHERE);
            for (d, n) in ds
                .iter_mut()
                .zip([x, area.width - 1 - x, y, area.height - 1 - y])
            {
                *d = (*d).min(n as u8);
            }
        }
        for &key in &area.extra_tiles {
            distances[index(key)] = Some(ANYWHERE);
        }
        // Animation DMA owns the whole row and events can replace a tile.
        // Keep these live across the seam, but schedule the initial image
        // from actual placements. Unused animation cells need only be ready
        // when animation resumes at the handoff.
        for &base in &animations {
            if distances[base..base + 16].iter().any(Option::is_some) {
                for i in base..base + 16 {
                    display[i] = distances[i].unwrap_or([254; 4]);
                    distances[i] = Some(ANYWHERE);
                }
            }
        }
        for &i in &special[area.id] {
            if let Some(ds) = distances[i]
                && ds != ANYWHERE
            {
                display[i] = ds;
                distances[i] = Some(ANYWHERE);
            }
        }
        let mut local = BTreeSet::new();
        for (i, d) in distances.iter_mut().enumerate() {
            if let Some(ds) = d.take() {
                let visible = if ds == ANYWHERE { display[i] } else { ds };
                lists[area.id].push((i, ds, visible));
                display[i] = ANYWHERE;
                local.insert(keys[i]);
                used[i] = true;
            }
        }
        tiles.push(local);
    }

    // Put complete animation rows first. All sixteen members have the
    // same neighbors, so they get consecutive slots starting on a row.
    let mut ids = vec![usize::MAX; keys.len()];
    let mut selected = Vec::new();
    for base in animations {
        if used[base] {
            for i in base..base + 16 {
                ids[i] = selected.len();
                selected.push(keys[i]);
            }
        }
    }
    let animated = selected.len();
    for i in 0..keys.len() {
        if used[i] && ids[i] == usize::MAX {
            ids[i] = selected.len();
            selected.push(keys[i]);
        }
    }
    let n = selected.len();
    let words = n.div_ceil(64);
    let mut graph = vec![vec![0u64; words]; n];
    let mut masks = vec![vec![0u64; words]; lists.len()];
    for (a, list) in lists.iter_mut().enumerate() {
        for (i, _, _) in &mut *list {
            *i = ids[*i];
            include(&mut masks[a], *i);
        }
        for &(i, _, _) in &*list {
            merge(&mut graph[i], &masks[a]);
        }
    }

    // For each distance from the seam, build a prefix of all characters
    // within that distance. Two tiles may share a slot when the gap between
    // their nearest edges spans the viewport plus 16 scroll steps.
    let mut directed = Vec::new();
    for &(a, b) in pairs {
        let edge = find_side(layout, a, b);
        for (from, to, side) in [(a, b, edge), (b, a, edge.map(|s| s ^ 1))] {
            directed.push((from, to, side));
            let Some(s) = side else {
                for &(i, _, _) in &lists[from] {
                    merge(&mut graph[i], &masks[to]);
                }
                continue;
            };
            let limit = if s < 2 { 48 } else { 44 };
            let mut near = vec![vec![0u64; words]; limit + 1];
            for &(i, d, _) in &lists[to] {
                let distance = usize::from(d[s ^ 1]);
                if d == ANYWHERE {
                    include(&mut near[0], i);
                } else if distance < limit {
                    include(&mut near[distance + 1], i);
                }
            }
            for step in 1..=limit {
                let (prefix, rest) = near.split_at_mut(step);
                merge(&mut rest[0], &prefix[step - 1]);
            }
            for &(i, d, _) in &lists[from] {
                let other = if d == ANYWHERE {
                    &masks[to]
                } else {
                    &near[limit.saturating_sub(usize::from(d[s]))]
                };
                merge(&mut graph[i], other);
            }
        }
    }

    // Group tiles with the same unrestricted uses before sorting by degree.
    // These often have to arrive together in the very first VBlank.
    let mut patterns = vec![[0u64; 3]; n];
    for (area, list) in lists.iter().enumerate() {
        for &(id, ds, _) in list {
            if ds == ANYWHERE {
                include(&mut patterns[id], area);
            }
        }
    }
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by_cached_key(|&i| {
        let mut degree = 0;
        for word in &graph[i] {
            degree += word.count_ones();
        }
        (i >= animated, Reverse(patterns[i]), Reverse(degree))
    });
    let mut blocked = vec![[0u64; CHARACTER_CAPACITY / 64]; n];
    let mut colors = vec![0; n];
    let mut slots = BTreeMap::new();
    for i in order {
        let mut slot = 0;
        for mask in blocked[i] {
            slot += mask.trailing_ones() as usize;
            if mask != u64::MAX {
                break;
            }
        }
        ensure!(
            slot < CHARACTER_CAPACITY - 1,
            // DRAFT:
            "overworld character allocation reaches the transparent tile"
        );
        colors[i] = slot;
        slots.insert(selected[i], slot);
        for (word, &mask) in graph[i].iter().enumerate() {
            let mut bits = mask;
            while bits != 0 {
                include(
                    &mut blocked[word * 64 + bits.trailing_zeros() as usize],
                    slot,
                );
                bits &= bits - 1;
            }
        }
    }

    let mut crossings = vec![Vec::new(); lists.len()];
    for (from, to, side) in directed {
        let frames = if matches!(side, Some(0 | 1)) {
            32u8
        } else {
            28
        };
        let mut resident = [None; CHARACTER_CAPACITY];
        for &(i, d, _) in &lists[from] {
            resident[colors[i]] = Some((i, d));
        }
        let mut transfers = Vec::new();
        for &(i, _, d) in &lists[to] {
            let slot = colors[i];
            let mut first = 0;
            if let Some((old, dist)) = resident[slot] {
                // Animation tracks restart on entry, including shared tracks.
                if old == i {
                    if i >= animated {
                        continue;
                    }
                } else {
                    let s = side.unwrap();
                    // A vertical seam can be two pixels off a character
                    // boundary. Keep the partially visible row until the
                    // next step, including the final camera snap.
                    let extent = if s < 2 { frames - 1 } else { frames };
                    first = extent.saturating_sub(dist[s]).min(frames - 1);
                }
            }
            // Step zero moves eight pixels. At step f the incoming side
            // has f+1 columns/rows on screen and the source has frames-f-1.
            let mut last = 0;
            if let Some(s) = side
                && d != ANYWHERE
            {
                let distance = d[s ^ 1];
                // North snaps two extra pixels on the final step. The
                // south edge may already expose part of the next row.
                last = if s == 3 {
                    distance.saturating_sub(1)
                } else {
                    distance
                }
                .min(frames - 1);
            }
            transfers.push(Transfer { slot, first, last });
        }
        transfers.sort_by_key(|t| t.slot);
        crossings[to].push(Crossing {
            source: from as u8,
            destination: to as u8,
            frames,
            transfers,
        });
    }
    Ok(Allocation {
        slots,
        tiles,
        crossings,
    })
}
