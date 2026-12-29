// Module for displaying/editing an area
use hashbrown::HashMap;
use iced::{
    Element, Length, Padding, Point, Rectangle, Size,
    alignment::Vertical,
    mouse,
    widget::{
        Scrollable, Space, button, canvas, checkbox, column, container, pick_list, radio, row,
        scrollable::{Direction, Scrollbar},
        stack, text, text_input,
    },
};
use iced_aw::number_input;

use crate::{
    helpers::{alpha_blend, scale_color},
    message::{Message, SelectionSource},
    state::{
        Area, AreaId, AreaPosition, Background, BackgroundLayering, ColorIdx, EditorState,
        Entrance, EntranceKind, Focus, ObjectView, Palette, PaletteId, SecretKind, Sprite,
        SpriteKind, Tile, TileBlock, TileCoord, TileIdx, Tool, World, get_cloud_world,
        is_sprite_locked,
    },
};

use super::modal_background_style;

#[derive(Clone, Copy, PartialEq)]
struct CameraFollow(f32, &'static str);

impl std::fmt::Display for CameraFollow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.1)
    }
}

const CAMERA_FOLLOW_OPTIONS: [CameraFollow; 5] = [
    CameraFollow(1.5, "150%"),
    CameraFollow(1.0, "100%"),
    CameraFollow(0.5, "50%"),
    CameraFollow(0.25, "25%"),
    CameraFollow(0.0, "0%"),
];

/// Mark an 8x8 cell as having no tile to draw, in place of the transparency it would show.
fn draw_checkerboard(data: &mut [u8], row_stride: usize, tx: usize, ty: usize) {
    for y in 0..8 {
        for x in 0..8 {
            let addr = (ty * 8 + 1 + y) * row_stride + (tx * 8 + 1 + x) * 4;
            let color = if (x / 4 + y / 4) % 2 == 0 {
                [45, 45, 45, 255]
            } else {
                [60, 60, 60, 255]
            };
            data[addr..addr + 4].copy_from_slice(&color);
        }
    }
}

// We use two separate canvases: one for drawing the tile raster and one for the tile selection.
// This is to work around a limitation in Iced's rendering pipeline that does not allow drawing
// primitives (e.g. rectangles) on top of images within a single canvas.

struct AreaGrid<'a> {
    position: AreaPosition,
    room_map: bool,
    source: SelectionSource,
    grid_size: (TileCoord, TileCoord),
    area_id: AreaId,
    area: &'a Area,
    selected_layer_idx: usize,
    visible_layers: &'a [bool],
    palettes: &'a [Palette],
    palettes_id_idx_map: &'a HashMap<PaletteId, usize>,
    end_coords: Option<(TileCoord, TileCoord)>,
    pixel_size: f32,
    // thickness: f32,
    palette_only_brush: bool,
    tile_block: &'a TileBlock,
    identify_tile: bool,
    palette_idx: usize,
    tile_idx: Option<TileIdx>,
    identify_color: bool,
    color_idx: Option<ColorIdx>,
    tool: Tool,
    snap_grid_16: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum InternalStateAction {
    #[default]
    None,
    Selecting,
    Brushing,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct InternalState {
    action: InternalStateAction,
    coords: Option<Point<TileCoord>>,
}

fn clamped_position_in(
    p: Point,
    bounds: iced::Rectangle,
    size: (TileCoord, TileCoord),
    pixel_size: f32,
    snap_grid_16: bool,
) -> Point<TileCoord> {
    let x = f32::max(p.x - bounds.x - 1.0 - pixel_size / 2.0, 0.0) / (8.0 * pixel_size);
    let y = f32::max(p.y - bounds.y - 1.0 - pixel_size / 2.0, 0.0) / (8.0 * pixel_size);
    if snap_grid_16 {
        Point {
            x: ((x / 2.0) as TileCoord * 2).min(size.0 - 2),
            y: ((y / 2.0) as TileCoord * 2).min(size.1 - 2),
        }
    } else {
        Point {
            x: (x as TileCoord).min(size.0 - 1),
            y: (y as TileCoord).min(size.1 - 1),
        }
    }
}

impl AreaGrid<'_> {
    /// Whether the game needs a tile in every cell of the selected layer, since it is the bottom
    /// BG2 layer.
    fn requires_tiles(&self) -> bool {
        let base_layer_idx = self
            .area
            .layers
            .iter()
            .position(|layer| layer.background == Background::Bg2);
        !self.room_map
            && self.area.vanilla_map_id.is_some()
            && base_layer_idx == Some(self.selected_layer_idx)
    }

    /// Get the edit made by the Brush or Erase tool, which never empties a cell of a layer that
    /// requires tiles. The update does not check this, so that undo can restore an empty cell.
    fn get_paint_message(&self, coords: Point<TileCoord>) -> Option<Message> {
        if self.tool == Tool::Erase {
            if self.requires_tiles() {
                return None;
            }
            return Some(Message::AreaErase {
                position: self.position,
                room_map: self.room_map,
                area_id: self.area_id.clone(),
                layer_idx: self.selected_layer_idx,
                coords,
                size: if self.snap_grid_16 { 2 } else { 1 },
            });
        }
        let mut selection = self.tile_block.clone();
        if self.requires_tiles() {
            for (y, row) in selection.placements.iter_mut().enumerate() {
                for (x, placement) in row.iter_mut().enumerate() {
                    if placement.is_none()
                        && let Ok(current) = self.area.get_layer_placement(
                            false,
                            self.selected_layer_idx,
                            coords.x + x as TileCoord,
                            coords.y + y as TileCoord,
                        )
                    {
                        *placement = current;
                    }
                }
            }
        }
        Some(Message::AreaBrush {
            position: self.position,
            room_map: self.room_map,
            area_id: self.area_id.clone(),
            layer_idx: self.selected_layer_idx,
            coords,
            selection,
            palette_only: self.palette_only_brush,
        })
    }
}

impl<'a> canvas::Program<Message> for AreaGrid<'a> {
    type State = InternalState;

    fn update(
        &self,
        state: &mut Self::State,
        event: canvas::Event,
        bounds: iced::Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let was_hovered = state.coords.is_some();
        if let Some(p) = cursor.position_over(bounds) {
            state.coords = Some(clamped_position_in(
                p,
                bounds,
                self.grid_size,
                self.pixel_size,
                self.snap_grid_16,
            ));
        } else {
            state.coords = None;
        }
        if let canvas::Event::Mouse(mouse_event) = event {
            match mouse_event {
                mouse::Event::ButtonPressed(btn @ (mouse::Button::Left | mouse::Button::Right)) => {
                    if let Some(p) = cursor.position_over(bounds) {
                        match (self.tool, btn) {
                            (Tool::Brush | Tool::Erase, mouse::Button::Left) => {
                                state.action = InternalStateAction::Brushing;
                                let coords = clamped_position_in(
                                    p,
                                    bounds,
                                    self.grid_size,
                                    self.pixel_size,
                                    self.snap_grid_16,
                                );
                                return (
                                    canvas::event::Status::Captured,
                                    self.get_paint_message(coords),
                                );
                            }
                            (Tool::Select, mouse::Button::Left | mouse::Button::Right)
                            | (Tool::Brush | Tool::Erase, mouse::Button::Right) => {
                                state.action = InternalStateAction::Selecting;
                                return (
                                    canvas::event::Status::Captured,
                                    Some(Message::StartTileSelection(
                                        clamped_position_in(
                                            p,
                                            bounds,
                                            self.grid_size,
                                            self.pixel_size,
                                            self.snap_grid_16,
                                        ),
                                        self.source,
                                    )),
                                );
                            }
                            _ => {}
                        }
                    };
                }
                mouse::Event::ButtonReleased(mouse::Button::Left | mouse::Button::Right) => {
                    let state0 = *state;
                    state.action = InternalStateAction::None;
                    if state0.action == InternalStateAction::Selecting {
                        let coords = if let Some(p) = cursor.position() {
                            clamped_position_in(
                                p,
                                bounds,
                                self.grid_size,
                                self.pixel_size,
                                self.snap_grid_16,
                            )
                        } else if let Some(c) = self.end_coords {
                            Point::new(c.0, c.1)
                        } else {
                            return (canvas::event::Status::Ignored, None);
                        };
                        return (
                            canvas::event::Status::Captured,
                            Some(Message::EndTileSelection(coords)),
                        );
                    }
                }
                mouse::Event::CursorMoved { .. } => match state.action {
                    InternalStateAction::None => {
                        if let Some(p) = cursor.position_over(bounds) {
                            return (
                                canvas::event::Status::Captured,
                                Some(Message::HoverArea(
                                    clamped_position_in(
                                        p,
                                        bounds,
                                        self.grid_size,
                                        self.pixel_size,
                                        self.snap_grid_16,
                                    ),
                                    self.source,
                                )),
                            );
                        } else if was_hovered {
                            return (
                                canvas::event::Status::Ignored,
                                Some(Message::HoverAreaEnd(self.source)),
                            );
                        }
                    }
                    InternalStateAction::Selecting => {
                        if let Some(p) = cursor.position() {
                            return (
                                canvas::event::Status::Captured,
                                Some(Message::ProgressTileSelection(clamped_position_in(
                                    p,
                                    bounds,
                                    self.grid_size,
                                    self.pixel_size,
                                    self.snap_grid_16,
                                ))),
                            );
                        } else {
                            return (
                                canvas::event::Status::Captured,
                                Some(Message::HoverAreaEnd(self.source)),
                            );
                        }
                    }
                    InternalStateAction::Brushing => {
                        if let Some(p) = cursor.position() {
                            let coords = clamped_position_in(
                                p,
                                bounds,
                                self.grid_size,
                                self.pixel_size,
                                self.snap_grid_16,
                            );
                            return (
                                canvas::event::Status::Captured,
                                self.get_paint_message(coords),
                            );
                        } else {
                            return (
                                canvas::event::Status::Captured,
                                Some(Message::HoverAreaEnd(self.source)),
                            );
                        }
                    }
                },
                mouse::Event::CursorLeft if was_hovered => {
                    return (
                        canvas::event::Status::Ignored,
                        Some(Message::HoverAreaEnd(self.source)),
                    );
                }
                _ => {}
            }
        }
        (canvas::event::Status::Ignored, None)
    }

    fn draw(
        &self,
        state: &InternalState,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let mut color_bytes: Vec<Vec<[u8; 3]>> = vec![];

        for i in 0..self.palettes.len() {
            let mut colors = self.palettes[i].colors;
            colors[0] = self.area.bg_color;
            let cb = colors
                .iter()
                .map(|&[r, g, b]| [scale_color(r), scale_color(g), scale_color(b)])
                .collect();
            color_bytes.push(cb);
        }

        // Add a pixel of transparent padding around the image, since Iced's
        // "nearest neighbor" filter results in the edge pixels having the wrong size.
        let num_cols = self.grid_size.0 as usize * 8 + 2;
        let num_rows = self.grid_size.1 as usize * 8 + 2;
        let mut data: Vec<u8> = vec![0; num_rows * num_cols * 4];
        let mut bg1_data = vec![0; data.len()];
        let mut bg2_data = vec![0; data.len()];
        let col_stride = 4;
        let row_stride = num_cols * col_stride;
        let bg = self.area.bg_color.map(scale_color);
        for y in 1..num_rows - 1 {
            for x in 1..num_cols - 1 {
                let addr = y * row_stride + x * col_stride;
                data[addr..addr + 3].copy_from_slice(&bg);
                data[addr + 3] = 255;
            }
        }
        // The game needs a BG2 tile in every cell, even a transparent one. Look for empty cells
        // unless only BG1 is shown.
        let mut find_empty = false;
        let mut has_bg2_tile =
            vec![vec![false; self.grid_size.0 as usize]; self.grid_size.1 as usize];
        for (layer_idx, layer) in self.area.layers.iter().enumerate() {
            let visible = match self.position {
                AreaPosition::Main => self.visible_layers.get(layer_idx) == Some(&true),
                AreaPosition::Side => layer_idx == self.selected_layer_idx,
            };
            if !visible {
                continue;
            }
            let tiles = if self.room_map {
                let Some(map) = &layer.map else {
                    continue;
                };
                map
            } else {
                &layer.tiles
            };
            if layer.background == Background::Bg2
                && self.position == AreaPosition::Main
                && !self.room_map
                && self.area.vanilla_map_id.is_some()
            {
                find_empty = true;
            }
            let layer_data = if self.room_map || layer.background == Background::Bg2 {
                &mut bg2_data
            } else {
                &mut bg1_data
            };
            for (ty, row) in tiles.iter().enumerate() {
                for (tx, placement) in row.iter().enumerate() {
                    let Some(placement) = placement else {
                        continue;
                    };
                    if layer.background == Background::Bg2 {
                        has_bg2_tile[ty][tx] = true;
                    }
                    let palette_id = placement.palette;
                    let Some(&palette_idx) = self.palettes_id_idx_map.get(&palette_id) else {
                        draw_checkerboard(layer_data, row_stride, tx, ty);
                        continue;
                    };
                    let tile_idx = placement.tile;
                    if tile_idx as usize >= self.palettes[palette_idx].tiles.len() {
                        draw_checkerboard(layer_data, row_stride, tx, ty);
                        continue;
                    }
                    let flip = placement.flip;
                    let tile = self.palettes[palette_idx].tiles[tile_idx as usize];
                    let tile = flip.apply_to_tile(tile);
                    let cb = &color_bytes[palette_idx];
                    let mut tile_addr = (ty * 8 + 1) * row_stride + (tx * 8 + 1) * col_stride;

                    let illegal_flip = match flip {
                        crate::state::Flip::None => false,
                        crate::state::Flip::Horizontal => !tile.h_flippable,
                        crate::state::Flip::Vertical => !tile.v_flippable,
                        crate::state::Flip::Both => !tile.h_flippable || !tile.v_flippable,
                    };
                    let identify_tile = self.identify_tile
                        && self.palette_idx == palette_idx
                        && self.tile_idx == Some(tile_idx);
                    for row in &tile.pixels {
                        let mut addr = tile_addr;
                        for &color_idx in row {
                            layer_data[addr..addr + 4].fill(0);
                            if color_idx == 0 {
                                addr += 4;
                                continue;
                            }
                            let mut color = cb[color_idx as usize];
                            let identify_color = self.identify_color
                                && self.color_idx == Some(color_idx)
                                && self.palette_idx == palette_idx;

                            if illegal_flip && !self.identify_tile && !self.identify_color {
                                let red_highlight = [255, 0, 0];
                                let alpha = 0.5;
                                color = alpha_blend(color, red_highlight, alpha);
                            }

                            let pink_highlight = [255, 105, 180];
                            if identify_tile {
                                let alpha = 0.5;
                                color = alpha_blend(color, pink_highlight, alpha);
                            } else if identify_color {
                                color = pink_highlight;
                            }
                            layer_data[addr..(addr + 3)].copy_from_slice(&color);
                            layer_data[addr + 3] = 255;
                            addr += 4;
                        }
                        tile_addr += row_stride;
                    }
                }
            }
        }
        if find_empty {
            for (ty, row) in has_bg2_tile.iter().enumerate() {
                for (tx, &has_tile) in row.iter().enumerate() {
                    if !has_tile {
                        draw_checkerboard(&mut bg2_data, row_stride, tx, ty);
                    }
                }
            }
        }
        for addr in (0..data.len()).step_by(4) {
            if self.position == AreaPosition::Side {
                for layer_data in [&bg1_data, &bg2_data] {
                    if layer_data[addr + 3] != 0 {
                        data[addr..addr + 3].copy_from_slice(&layer_data[addr..addr + 3]);
                    }
                }
                continue;
            }
            match if self.room_map {
                BackgroundLayering::None
            } else {
                self.area.bg_layering
            } {
                BackgroundLayering::None => {
                    if bg2_data[addr + 3] != 0 {
                        data[addr..addr + 3].copy_from_slice(&bg2_data[addr..addr + 3]);
                    }
                }
                BackgroundLayering::Backdrop => {
                    for layer_data in [&bg1_data, &bg2_data] {
                        if layer_data[addr + 3] != 0 {
                            data[addr..addr + 3].copy_from_slice(&layer_data[addr..addr + 3]);
                        }
                    }
                }
                BackgroundLayering::HalfAdd => {
                    if bg2_data[addr + 3] != 0 {
                        data[addr..addr + 3].copy_from_slice(&bg2_data[addr..addr + 3]);
                    }
                    if bg1_data[addr + 3] != 0 {
                        for channel in 0..3 {
                            data[addr + channel] = ((data[addr + channel] as u16
                                + bg1_data[addr + channel] as u16)
                                / 2) as u8;
                        }
                    }
                }
            }
        }

        if self.tool == Tool::Brush && self.end_coords.is_none() {
            // Overlay the block to be pasted/brushed onto the area:
            if let Some(Point {
                x: base_x,
                y: base_y,
            }) = state.coords
            {
                let base_addr =
                    (base_y * 8 + 1) as usize * row_stride + (base_x * 8 + 1) as usize * col_stride;
                let alpha = 0.75;
                for ty in 0..self.tile_block.size.1 as usize {
                    for tx in 0..self.tile_block.size.0 as usize {
                        if tx + base_x as usize >= self.grid_size.0 as usize
                            || ty + base_y as usize >= self.grid_size.1 as usize
                        {
                            continue;
                        }
                        let Some(placement) = self.tile_block.placements[ty][tx] else {
                            continue;
                        };
                        if self.palette_only_brush
                            && self
                                .area
                                .get_layer_placement(
                                    self.room_map,
                                    self.selected_layer_idx,
                                    base_x + tx as TileCoord,
                                    base_y + ty as TileCoord,
                                )
                                .ok()
                                .flatten()
                                .is_none()
                        {
                            continue;
                        }
                        let palette_id = placement.palette;
                        if let Some(&palette_idx) = self.palettes_id_idx_map.get(&palette_id) {
                            let tile = if self.palette_only_brush {
                                let x1 = base_x + tx as TileCoord;
                                let y1 = base_y + ty as TileCoord;
                                let destination = self
                                    .area
                                    .get_layer_placement(
                                        self.room_map,
                                        self.selected_layer_idx,
                                        x1,
                                        y1,
                                    )
                                    .unwrap()
                                    .unwrap();
                                let tile_idx = destination.tile;
                                let flip = destination.flip;
                                let clamped_tile_idx = std::cmp::min(
                                    tile_idx,
                                    self.palettes[palette_idx].tiles.len() as TileIdx - 1,
                                );
                                // TODO: indicate out-of-bounds tile index with some consistent broken tile indicator
                                let t = *self.palettes[palette_idx]
                                    .tiles
                                    .get(clamped_tile_idx as usize)
                                    .unwrap();
                                flip.apply_to_tile(t)
                            } else {
                                let tile_idx = placement.tile;
                                let flip = placement.flip;
                                let t = if (tile_idx as usize)
                                    < self.palettes[palette_idx].tiles.len()
                                {
                                    self.palettes[palette_idx].tiles[tile_idx as usize]
                                } else {
                                    Tile::default()
                                };
                                flip.apply_to_tile(t)
                            };
                            let cb = &color_bytes[palette_idx];
                            let mut tile_addr =
                                base_addr + ty * 8 * row_stride + tx * 8 * col_stride;
                            for row in &tile.pixels {
                                let mut addr = tile_addr;
                                for &color_idx in row {
                                    if color_idx == 0 {
                                        addr += 4;
                                        continue;
                                    }
                                    let old_color = [data[addr], data[addr + 1], data[addr + 2]];
                                    let new_color = cb[color_idx as usize];
                                    let blended_color = alpha_blend(old_color, new_color, alpha);
                                    data[addr..addr + 3].copy_from_slice(&blended_color);
                                    addr += 4;
                                }
                                tile_addr += row_stride;
                            }
                        } else {
                            // TODO: draw some indicator of the broken tile (due to invalid palette reference)
                        }
                    }
                }
            }
        }

        let image = iced::advanced::image::Image::new(iced::advanced::image::Handle::from_rgba(
            num_cols as u32,
            num_rows as u32,
            data,
        ))
        .filter_method(iced::widget::image::FilterMethod::Nearest);

        frame.draw_image(
            Rectangle::new(
                Point::new(0.0, 0.0),
                Size {
                    width: num_cols as f32 * self.pixel_size,
                    height: num_rows as f32 * self.pixel_size,
                },
            ),
            image,
        );

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _interaction: &Self::State,
        bounds: iced::Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            match self.tool {
                Tool::Select => mouse::Interaction::default(),
                Tool::Brush => mouse::Interaction::Crosshair,
                Tool::Erase if self.requires_tiles() => mouse::Interaction::NotAllowed,
                Tool::Erase => mouse::Interaction::Cell,
                Tool::Move => mouse::Interaction::NotAllowed,
            }
        } else {
            mouse::Interaction::default()
        }
    }
}

struct AreaSelect {
    top: TileCoord,
    bottom: TileCoord,
    left: TileCoord,
    right: TileCoord,
    selecting_active: bool,
    pixel_size: f32,
    show_grid_16: bool,
    snap_grid_16: bool,
    grid_alpha: f32,
    hover_coords: Option<(TileCoord, TileCoord)>,
}

impl canvas::Program<Message> for AreaSelect {
    // No internal state
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if !self.selecting_active && !self.show_grid_16 && self.hover_coords.is_none() {
            return vec![];
        }

        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let pixel_size_x =
            self.pixel_size * bounds.size().width / (bounds.size().width - self.pixel_size);
        let pixel_size_y =
            self.pixel_size * bounds.size().height / (bounds.size().height - self.pixel_size);
        if self.show_grid_16 {
            let rows16 = (bounds.size().height / (pixel_size_y * 16.0)) as u16;
            let cols16 = (bounds.size().width / (pixel_size_x * 16.0)) as u16;

            let path = canvas::Path::new(|p| {
                for i in 0..=rows16 {
                    let x = i as f32 * pixel_size_x * 16.0 + pixel_size_x / 2.0;
                    p.move_to(Point::new(x, self.pixel_size / 2.0));
                    p.line_to(Point::new(x, bounds.height - self.pixel_size / 2.0));
                }
                for i in 0..=cols16 {
                    let y = i as f32 * pixel_size_y * 16.0 + pixel_size_y / 2.0;
                    p.move_to(Point::new(self.pixel_size / 2.0, y));
                    p.line_to(Point::new(bounds.width - self.pixel_size / 2.0, y));
                }
            });
            frame.stroke(
                &path,
                canvas::Stroke {
                    style: canvas::stroke::Style::Solid(iced::Color::from_rgba(
                        1.0,
                        1.0,
                        1.0,
                        self.grid_alpha,
                    )),
                    width: 1.0,
                    ..Default::default()
                },
            );
        }

        if self.selecting_active {
            let x0 = self.left as f32 * pixel_size_x * 8.0 + pixel_size_x / 2.0;
            let x1 = (self.right + 1) as f32 * pixel_size_x * 8.0 + pixel_size_x / 2.0;
            let y0 = self.top as f32 * pixel_size_y * 8.0 + pixel_size_y / 2.0;
            let y1 = (self.bottom + 1) as f32 * pixel_size_y * 8.0 + pixel_size_y / 2.0;
            let path = canvas::Path::rectangle(
                iced::Point { x: x0, y: y0 },
                Size {
                    width: x1 - x0,
                    height: y1 - y0,
                },
            );
            frame.stroke(
                &path,
                canvas::Stroke {
                    style: canvas::stroke::Style::Solid(iced::Color::BLACK),
                    width: 1.0,
                    line_join: canvas::LineJoin::Miter,
                    ..Default::default()
                },
            );
            frame.stroke(
                &path,
                canvas::Stroke {
                    style: canvas::stroke::Style::Solid(iced::Color::WHITE),
                    width: 1.0,
                    line_dash: canvas::LineDash {
                        offset: 0,
                        segments: &[4.0, 4.0],
                    },
                    line_join: canvas::LineJoin::Miter,
                    ..Default::default()
                },
            );
        } else if let Some(h) = self.hover_coords {
            let x0 = h.0 as f32 * pixel_size_x * 8.0 + pixel_size_x / 2.0;
            let mut x1 = (h.0 + 1) as f32 * pixel_size_x * 8.0 + pixel_size_x / 2.0;
            let y0 = h.1 as f32 * pixel_size_y * 8.0 + pixel_size_y / 2.0;
            let mut y1 = (h.1 + 1) as f32 * pixel_size_y * 8.0 + pixel_size_y / 2.0;
            if self.snap_grid_16 {
                x1 += 8.0 * pixel_size_x;
                y1 += 8.0 * pixel_size_y;
            }

            let path = canvas::Path::rectangle(
                iced::Point { x: x0, y: y0 },
                Size {
                    width: x1 - x0,
                    height: y1 - y0,
                },
            );
            frame.stroke(
                &path,
                canvas::Stroke {
                    style: canvas::stroke::Style::Solid(iced::Color::from_rgba(1.0, 1.0, 1.0, 0.3)),
                    width: 1.0,
                    ..Default::default()
                },
            );
        }
        vec![frame.into_geometry()]
    }
}

/// Entrance boxes over the main area, which can be selected and dragged to a new position.
struct AreaEntrances<'a> {
    area_id: AreaId,
    layer_idx: usize,
    layer_entrances: &'a [Entrance],
    entrances: Vec<Entrance>,
    selected: Option<u16>,
    /// Area size in 16x16 tiles.
    size: [i32; 2],
    pixel_size: f32,
}

#[derive(Default)]
struct EntranceDrag {
    destination: Option<u16>,
    start: [i32; 2],
    current: [i32; 2],
}

/// The 16x16 tile under `p`, which may lie outside the area.
fn find_tile_at(p: Point, bounds: Rectangle, pixel_size: f32) -> [i32; 2] {
    [
        ((p.x - bounds.x) / pixel_size - 1.0).div_euclid(16.0) as i32,
        ((p.y - bounds.y) / pixel_size - 1.0).div_euclid(16.0) as i32,
    ]
}

impl AreaEntrances<'_> {
    fn find_entrance_at(&self, tile: [i32; 2]) -> Option<&Entrance> {
        let mut found = None;
        for entrance in &self.entrances {
            for t in entrance.tiles.as_ref().unwrap() {
                if [i32::from(t[0]), i32::from(t[1])] == tile {
                    found = Some(entrance);
                }
            }
        }
        found
    }
}

impl canvas::Program<Message> for AreaEntrances<'_> {
    type State = EntranceDrag;

    fn update(
        &self,
        state: &mut EntranceDrag,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let canvas::Event::Mouse(mouse_event) = event else {
            return (canvas::event::Status::Ignored, None);
        };
        match mouse_event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let Some(p) = cursor.position_over(bounds) else {
                    return (canvas::event::Status::Ignored, None);
                };
                let tile = find_tile_at(p, bounds, self.pixel_size);
                let Some(entrance) = self.find_entrance_at(tile) else {
                    return (canvas::event::Status::Ignored, None);
                };
                *state = EntranceDrag {
                    destination: Some(entrance.destination),
                    start: tile,
                    current: tile,
                };
                (
                    canvas::event::Status::Captured,
                    Some(Message::SelectEntrance(Some(entrance.destination))),
                )
            }
            // The event's position is not adjusted for scrolling, unlike the cursor's.
            mouse::Event::CursorMoved { .. } if state.destination.is_some() => {
                if let Some(p) = cursor.position() {
                    state.current = find_tile_at(p, bounds, self.pixel_size);
                }
                (canvas::event::Status::Captured, None)
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                let Some(destination) = state.destination.take() else {
                    return (canvas::event::Status::Ignored, None);
                };
                let delta = [
                    state.current[0] - state.start[0],
                    state.current[1] - state.start[1],
                ];
                let Some(entrance) = self.entrances.iter().find(|e| e.destination == destination)
                else {
                    return (canvas::event::Status::Captured, None);
                };
                let mut tiles = Vec::new();
                for t in entrance.tiles.as_ref().unwrap() {
                    let x = i32::from(t[0]) + delta[0];
                    let y = i32::from(t[1]) + delta[1];
                    if x < 0 || y < 0 || x >= self.size[0] || y >= self.size[1] {
                        return (canvas::event::Status::Captured, None);
                    }
                    tiles.push([x as u8, y as u8]);
                }
                if delta == [0, 0] {
                    return (canvas::event::Status::Captured, None);
                }
                let mut layer_entrance = Entrance {
                    destination,
                    kind: None,
                    tiles: None,
                    exit_offset: None,
                    door: None,
                    direction: None,
                    removed: false,
                };
                for e in self.layer_entrances {
                    if e.destination == destination {
                        layer_entrance = e.clone();
                    }
                }
                layer_entrance.tiles = Some(tiles);
                (
                    canvas::event::Status::Captured,
                    Some(Message::SetLayerEntrance {
                        area_id: self.area_id.clone(),
                        layer_idx: self.layer_idx,
                        destination,
                        entrance: Some(layer_entrance),
                    }),
                )
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }

    fn draw(
        &self,
        state: &EntranceDrag,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let tile_size = 16.0 * self.pixel_size;
        for entrance in &self.entrances {
            let mut delta = [0, 0];
            if state.destination == Some(entrance.destination) {
                delta = [
                    state.current[0] - state.start[0],
                    state.current[1] - state.start[1],
                ];
            }
            let color = match entrance.kind {
                Some(EntranceKind::Pit) => iced::Color::from_rgb(0.0, 0.8, 1.0),
                Some(EntranceKind::Special | EntranceKind::Return) => {
                    iced::Color::from_rgb(0.9, 0.3, 1.0)
                }
                _ => iced::Color::from_rgb(1.0, 0.8, 0.0),
            };
            let mut corner = [i32::MAX; 2];
            for t in entrance.tiles.as_ref().unwrap() {
                let x = i32::from(t[0]) + delta[0];
                let y = i32::from(t[1]) + delta[1];
                corner = [corner[0].min(x), corner[1].min(y)];
                let top_left = Point::new(
                    (x as f32 * 16.0 + 1.0) * self.pixel_size,
                    (y as f32 * 16.0 + 1.0) * self.pixel_size,
                );
                let path = canvas::Path::rectangle(top_left, Size::new(tile_size, tile_size));
                frame.fill(&path, iced::Color { a: 0.35, ..color });
                frame.stroke(
                    &path,
                    canvas::Stroke {
                        style: canvas::stroke::Style::Solid(
                            if self.selected == Some(entrance.destination) {
                                iced::Color::WHITE
                            } else {
                                color
                            },
                        ),
                        width: if self.selected == Some(entrance.destination) {
                            2.0
                        } else {
                            1.0
                        },
                        ..Default::default()
                    },
                );
            }
            frame.fill_text(canvas::Text {
                content: format!("{:02X}", entrance.destination),
                position: Point::new(
                    (corner[0] as f32 * 16.0 + 2.0) * self.pixel_size,
                    (corner[1] as f32 * 16.0 + 2.0) * self.pixel_size,
                ),
                color: iced::Color::WHITE,
                size: (7.0 * self.pixel_size).into(),
                ..Default::default()
            });
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &EntranceDrag,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.destination.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if let Some(p) = cursor.position_over(bounds)
            && self
                .find_entrance_at(find_tile_at(p, bounds, self.pixel_size))
                .is_some()
        {
            return mouse::Interaction::Grab;
        }
        mouse::Interaction::None
    }
}

/// An object drawn as a labeled box over a 16x16 tile of the main area.
struct TileObject {
    tile: [u8; 2],
    label: String,
    color: iced::Color,
    movable: bool,
}

/// Object boxes over the main area, where any tile can be selected and movable objects can be
/// dragged to a new position.
struct AreaTileObjects<F> {
    objects: Vec<TileObject>,
    selected: Option<[u8; 2]>,
    /// Area size in 16x16 tiles.
    size: [i32; 2],
    pixel_size: f32,
    on_select: fn([u8; 2]) -> Message,
    /// Move the object at the first tile to the second, if allowed.
    on_move: F,
}

#[derive(Default)]
struct ObjectDrag {
    start: Option<[u8; 2]>,
    current: [i32; 2],
}

impl<F> AreaTileObjects<F> {
    /// The tile, if it is within the area.
    fn find_area_tile(&self, tile: [i32; 2]) -> Option<[u8; 2]> {
        if tile[0] < 0 || tile[1] < 0 || tile[0] >= self.size[0] || tile[1] >= self.size[1] {
            return None;
        }
        Some([tile[0] as u8, tile[1] as u8])
    }

    fn is_movable(&self, tile: [u8; 2]) -> bool {
        self.objects
            .iter()
            .any(|object| object.tile == tile && object.movable)
    }
}

impl<F: Fn([u8; 2], [u8; 2]) -> Option<Message>> canvas::Program<Message> for AreaTileObjects<F> {
    type State = ObjectDrag;

    fn update(
        &self,
        drag: &mut ObjectDrag,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let canvas::Event::Mouse(mouse_event) = event else {
            return (canvas::event::Status::Ignored, None);
        };
        match mouse_event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let Some(p) = cursor.position_over(bounds) else {
                    return (canvas::event::Status::Ignored, None);
                };
                let current = find_tile_at(p, bounds, self.pixel_size);
                let Some(tile) = self.find_area_tile(current) else {
                    return (canvas::event::Status::Ignored, None);
                };
                *drag = ObjectDrag {
                    start: self.is_movable(tile).then_some(tile),
                    current,
                };
                (
                    canvas::event::Status::Captured,
                    Some((self.on_select)(tile)),
                )
            }
            // The event's position is not adjusted for scrolling, unlike the cursor's.
            mouse::Event::CursorMoved { .. } if drag.start.is_some() => {
                if let Some(p) = cursor.position() {
                    drag.current = find_tile_at(p, bounds, self.pixel_size);
                }
                (canvas::event::Status::Captured, None)
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                let Some(start) = drag.start.take() else {
                    return (canvas::event::Status::Ignored, None);
                };
                let message = match self.find_area_tile(drag.current) {
                    Some(end) if end != start && self.is_movable(start) => {
                        (self.on_move)(start, end)
                    }
                    _ => None,
                };
                (canvas::event::Status::Captured, message)
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }

    fn draw(
        &self,
        drag: &ObjectDrag,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let tile_size = 16.0 * self.pixel_size;
        let get_top_left = |tile: [i32; 2]| {
            Point::new(
                (tile[0] as f32 * 16.0 + 1.0) * self.pixel_size,
                (tile[1] as f32 * 16.0 + 1.0) * self.pixel_size,
            )
        };
        for &TileObject {
            tile,
            ref label,
            color,
            ..
        } in &self.objects
        {
            let position = if drag.start == Some(tile) {
                drag.current
            } else {
                tile.map(i32::from)
            };
            let top_left = get_top_left(position);
            let path = canvas::Path::rectangle(top_left, Size::new(tile_size, tile_size));
            frame.fill(&path, iced::Color { a: 0.35, ..color });
            frame.stroke(
                &path,
                canvas::Stroke {
                    style: canvas::stroke::Style::Solid(color),
                    width: 1.0,
                    ..Default::default()
                },
            );
            frame.fill_text(canvas::Text {
                content: label.clone(),
                position: Point::new(top_left.x + self.pixel_size, top_left.y + self.pixel_size),
                color: iced::Color::WHITE,
                size: (7.0 * self.pixel_size).into(),
                ..Default::default()
            });
        }
        if let Some(tile) = self.selected {
            let position = if drag.start == Some(tile) {
                drag.current
            } else {
                tile.map(i32::from)
            };
            frame.stroke(
                &canvas::Path::rectangle(get_top_left(position), Size::new(tile_size, tile_size)),
                canvas::Stroke {
                    style: canvas::stroke::Style::Solid(iced::Color::WHITE),
                    width: 2.0,
                    ..Default::default()
                },
            );
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        drag: &ObjectDrag,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if drag.start.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if let Some(p) = cursor.position_over(bounds)
            && let Some(tile) = self.find_area_tile(find_tile_at(p, bounds, self.pixel_size))
            && self.is_movable(tile)
        {
            return mouse::Interaction::Grab;
        }
        mouse::Interaction::None
    }
}

/// The secrets that the visible layers define. One from a layer above the selected one cannot be
/// moved, since that layer would keep showing it at the old tile.
fn list_secret_objects(state: &EditorState) -> Vec<TileObject> {
    let mut objects = Vec::new();
    for (tile, (layer_idx, kind)) in state.resolve_visible_secrets(usize::MAX) {
        let label = match kind {
            SecretKind::None => continue,
            SecretKind::GreenRupee => "Rup",
            SecretKind::Hoarder => "Hrd",
            SecretKind::Bee => "Bee",
            SecretKind::RandomPack => "Rnd",
            SecretKind::Bomb => "Bmb",
            SecretKind::Heart => "Hrt",
            SecretKind::Hole => "Hol",
            SecretKind::Portal => "Por",
            SecretKind::Stairs => "Str",
            SecretKind::BombableEntrance => "Ent",
        };
        let color = match kind {
            SecretKind::Hole
            | SecretKind::Portal
            | SecretKind::Stairs
            | SecretKind::BombableEntrance => iced::Color::from_rgb(1.0, 0.4, 0.1),
            _ => iced::Color::from_rgb(0.2, 1.0, 0.4),
        };
        objects.push(TileObject {
            tile,
            label: label.to_owned(),
            color,
            movable: layer_idx <= state.main_layer_idx,
        });
    }
    objects
}

/// The sprites that the visible layers define, labeled by their initials, or by the first letters
/// of a single word.
fn list_sprite_objects(state: &EditorState) -> Vec<TileObject> {
    let mut objects = Vec::new();
    for (tile, (layer_idx, kind)) in state.resolve_visible_sprites(usize::MAX) {
        if kind == SpriteKind::None {
            continue;
        }
        let name = kind.to_string();
        let label = if name.contains(' ') {
            let mut initials = String::new();
            for word in name.split(' ') {
                initials.extend(word.chars().take(1));
            }
            initials.to_uppercase()
        } else {
            name.chars().take(3).collect()
        };
        let locked = is_sprite_locked(kind);
        objects.push(TileObject {
            tile,
            label,
            color: if locked {
                iced::Color::from_rgb(0.9, 0.9, 0.9)
            } else {
                iced::Color::from_rgb(1.0, 0.2, 0.3)
            },
            movable: !locked && layer_idx <= state.main_layer_idx,
        });
    }
    objects
}

/// Replace the selected layer's shown sprite list.
fn set_sprites(state: &EditorState, sprites: Vec<Sprite>, selected: [u8; 2]) -> Message {
    let layer = &state.main_area().layers[state.main_layer_idx];
    let (sprites, sprites_after_agahnim) =
        if state.sprites_after_agahnim && layer.sprites_after_agahnim.is_some() {
            (layer.sprites.clone(), Some(sprites))
        } else {
            (sprites, layer.sprites_after_agahnim.clone())
        };
    Message::SetLayerSprites {
        area_id: state.main_area_id.clone(),
        layer_idx: state.main_layer_idx,
        sprites,
        sprites_after_agahnim,
        selected: Some(selected),
        show_after_agahnim: state.sprites_after_agahnim,
    }
}

pub fn area_grid_view(
    state: &EditorState,
    position: AreaPosition,
    room_map: bool,
) -> Element<'_, Message> {
    let area = state.area(position);
    let (num_cols, num_rows) = area.get_grid_size(room_map);
    let pixel_size = if room_map {
        (224.0 / (num_cols.max(num_rows).max(8) as f32 * 8.0 + 2.0))
            .floor()
            .max(1.0)
    } else {
        state.global_config.pixel_size
    };
    let source = if room_map {
        SelectionSource::RoomMap
    } else {
        SelectionSource::Area(position)
    };

    let mut left = 0;
    let mut right = 0;
    let mut top = 0;
    let mut bottom = 0;

    if let (Some(p0), Some(p1)) = (state.start_coords, state.end_coords) {
        left = p0.0.min(p1.0);
        right = p0.0.max(p1.0);
        top = p0.1.min(p1.1);
        bottom = p0.1.max(p1.1);
    }

    if state.snap_grid_16 {
        right += 1;
        bottom += 1;
    }

    let grid = stack![
        canvas(AreaGrid {
            position,
            room_map,
            source,
            grid_size: (num_cols, num_rows),
            area_id: state.area_id(position).clone(),
            area: state.area(position),
            selected_layer_idx: state.selected_layer_idx(position),
            visible_layers: state.get_visible_layers(),
            palettes: &state.palettes,
            palettes_id_idx_map: &state.palettes_id_idx_map,
            pixel_size,
            end_coords: state.end_coords,
            // thickness: 1.0,
            palette_only_brush: state.shift_brush,
            tile_block: &state.selected_tile_block,
            identify_tile: state.identify_tile,
            palette_idx: state.palette_idx,
            tile_idx: state.tile_idx,
            identify_color: state.identify_color,
            color_idx: state.color_idx,
            tool: state.tool,
            snap_grid_16: state.snap_grid_16,
        })
        .width((num_cols as f32 * 8.0 + 2.0) * pixel_size)
        .height((num_rows as f32 * 8.0 + 2.0) * pixel_size),
        canvas(AreaSelect {
            selecting_active: state.selection_source == source
                && state.start_coords.is_some()
                && state.end_coords.is_some(),
            left,
            right,
            top,
            bottom,
            pixel_size,
            show_grid_16: state.show_grid_16,
            snap_grid_16: state.snap_grid_16,
            hover_coords: match (source, state.hover_source) {
                (SelectionSource::Area(_), Some(SelectionSource::Area(_)))
                | (SelectionSource::RoomMap, Some(SelectionSource::RoomMap)) => state.hover_coords,
                _ => None,
            },
            grid_alpha: state.global_config.grid_alpha,
        })
        .width((num_cols as f32 * 8.0 + 2.0) * pixel_size)
        .height((num_rows as f32 * 8.0 + 2.0) * pixel_size),
    ];
    let object_view = if position == AreaPosition::Main && !room_map {
        state.object_view
    } else {
        ObjectView::None
    };
    let grid = if object_view == ObjectView::Entrances {
        let layer_idx = state.main_layer_idx;
        grid.push(
            canvas(AreaEntrances {
                area_id: state.main_area_id.clone(),
                layer_idx,
                layer_entrances: &area.layers[layer_idx].entrances,
                entrances: state.resolve_visible_entrances(),
                selected: state.selected_entrance,
                size: [i32::from(num_cols / 2), i32::from(num_rows / 2)],
                pixel_size,
            })
            .width((num_cols as f32 * 8.0 + 2.0) * pixel_size)
            .height((num_rows as f32 * 8.0 + 2.0) * pixel_size),
        )
    } else if object_view == ObjectView::Secrets {
        grid.push(
            canvas(AreaTileObjects {
                objects: list_secret_objects(state),
                selected: state.selected_secret,
                size: [i32::from(num_cols / 2), i32::from(num_rows / 2)],
                pixel_size,
                on_select: Message::SelectSecret,
                on_move: |start, end| {
                    let (_, kind) = state.resolve_visible_secrets(usize::MAX)[&start];
                    Some(Message::SetLayerSecrets {
                        area_id: state.main_area_id.clone(),
                        layer_idx: state.main_layer_idx,
                        secrets: state
                            .build_changed_secrets(&[(start, SecretKind::None), (end, kind)]),
                        selected: Some(end),
                    })
                },
            })
            .width((num_cols as f32 * 8.0 + 2.0) * pixel_size)
            .height((num_rows as f32 * 8.0 + 2.0) * pixel_size),
        )
    } else if object_view == ObjectView::Sprites {
        grid.push(
            canvas(AreaTileObjects {
                objects: list_sprite_objects(state),
                selected: state.selected_sprite,
                size: [i32::from(num_cols / 2), i32::from(num_rows / 2)],
                pixel_size,
                on_select: Message::SelectSprite,
                on_move: |start, end| {
                    let sprites = state.resolve_visible_sprites(usize::MAX);
                    // A locked sprite cannot be replaced.
                    if let Some(&(_, kind)) = sprites.get(&end)
                        && is_sprite_locked(kind)
                    {
                        return None;
                    }
                    let (_, kind) = sprites[&start];
                    let changed =
                        state.build_changed_sprites(&[(start, SpriteKind::None), (end, kind)]);
                    Some(set_sprites(state, changed, end))
                },
            })
            .width((num_cols as f32 * 8.0 + 2.0) * pixel_size)
            .height((num_rows as f32 * 8.0 + 2.0) * pixel_size),
        )
    } else {
        grid
    };
    if room_map {
        return grid.into();
    }
    Scrollable::with_direction(
        column![grid].padding(Padding::new(0.0).right(16.0).bottom(16.0)),
        Direction::Both {
            vertical: Scrollbar::default(),
            horizontal: Scrollbar::default(),
        },
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

pub fn main_area_controls(state: &EditorState) -> Element<'_, Message> {
    row![
        text("Area"),
        pick_list(
            state.area_names.clone(),
            Some(state.main_area().name.clone()),
            |x| Message::SelectArea(AreaPosition::Main, x)
        )
        .on_open(Message::Focus(Focus::PickArea(AreaPosition::Main)))
        .width(200),
        button(text("\u{F64D}").font(iced_fonts::BOOTSTRAP_FONT))
            .style(button::success)
            .on_press(Message::AddAreaDialogue),
        button(text("\u{F4CB}").font(iced_fonts::BOOTSTRAP_FONT))
            .on_press(Message::EditAreaDialogue),
        text("Theme"),
        pick_list(
            state.get_area_themes(&state.main_area().name),
            Some(state.main_area().theme.clone()),
            |x| Message::SelectTheme(AreaPosition::Main, x)
        )
        .on_open(Message::Focus(Focus::PickTheme(AreaPosition::Main)))
        .width(200),
        button(text("\u{F64D}").font(iced_fonts::BOOTSTRAP_FONT))
            .style(button::success)
            .on_press(Message::AddThemeDialogue),
        button(text("\u{F4CB}").font(iced_fonts::BOOTSTRAP_FONT))
            .on_press(Message::RenameThemeDialogue),
        button(text("Layers"))
            .style(if state.layer_drawer_open {
                button::primary
            } else {
                button::secondary
            })
            .on_press(Message::ToggleLayerDrawer),
        button(text("Conditions"))
            .style(if state.edge_preview_open {
                button::primary
            } else {
                button::secondary
            })
            .on_press(Message::ToggleEdgePreview),
        text("Objects"),
        pick_list(
            ObjectView::ALL,
            Some(state.object_view),
            Message::SetObjectView
        )
        .width(120),
    ]
    .spacing(10)
    .clip(true)
    .align_y(iced::alignment::Vertical::Center)
    .into()
}

pub fn side_area_controls(state: &EditorState) -> Element<'_, Message> {
    let layer_names: Vec<String> = state
        .side_area()
        .layers
        .iter()
        .map(|layer| layer.name.clone())
        .collect();
    let find_layer = layer_names.clone();
    row![
        pick_list(
            state.area_names.clone(),
            Some(state.side_area().name.clone()),
            |x| Message::SelectArea(AreaPosition::Side, x)
        )
        .on_open(Message::Focus(Focus::PickArea(AreaPosition::Side)))
        .width(125),
        pick_list(
            state.get_area_themes(&state.side_area().name),
            Some(state.side_area().theme.clone()),
            |x| Message::SelectTheme(AreaPosition::Side, x)
        )
        .on_open(Message::Focus(Focus::PickTheme(AreaPosition::Side)))
        .width(125),
        pick_list(
            layer_names,
            Some(state.side_area().layers[state.side_layer_idx].name.clone()),
            move |name| Message::SelectLayer(
                AreaPosition::Side,
                find_layer.iter().position(|layer| layer == &name).unwrap()
            )
        )
        .width(150),
    ]
    .spacing(10)
    .clip(true)
    .align_y(iced::alignment::Vertical::Center)
    .into()
}

pub fn layer_drawer_view(state: &EditorState) -> Element<'_, Message> {
    let area_id = state.main_area_id.clone();
    let selected = state.main_layer_idx;
    let layers = &state.main_area().layers;
    let bg2_count = layers
        .iter()
        .filter(|layer| layer.background == Background::Bg2)
        .count();

    let visibility = state.get_visible_layers();
    let mut list = column![];
    for (layer_idx, layer) in layers.iter().enumerate() {
        let row_button = button(text(&layer.name).width(Length::Fill))
            .style(if layer_idx == selected {
                button::primary
            } else {
                button::secondary
            })
            .width(Length::Fill)
            .on_press(Message::SelectLayer(AreaPosition::Main, layer_idx));
        list = list.push(
            row![
                checkbox("", visibility.get(layer_idx) == Some(&true)).on_toggle_maybe(
                    if state.preview_conditions {
                        None
                    } else {
                        Some(move |_| Message::ToggleLayerVisibility(layer_idx))
                    }
                ),
                row_button,
            ]
            .spacing(5)
            .align_y(Vertical::Center),
        );
    }

    let can_delete =
        layers.len() > 1 && (layers[selected].background != Background::Bg2 || bg2_count > 1);
    let backgrounds = if layers[selected].background == Background::Bg2 && bg2_count == 1 {
        vec![Background::Bg2]
    } else {
        vec![Background::Bg1, Background::Bg2]
    };
    let delete = button(text("\u{F63B}").font(iced_fonts::BOOTSTRAP_FONT)).style(button::danger);
    let delete = if can_delete {
        delete.on_press(Message::DeleteLayer {
            position: AreaPosition::Main,
            area_id: area_id.clone(),
            layer_idx: selected,
        })
    } else {
        delete
    };

    let mut condition_controls = column![
        text("Condition"),
        text_input("Enter condition", &layers[selected].condition).on_input(move |condition| {
            Message::SetLayerCondition {
                area_id: state.main_area_id.clone(),
                layer_idx: selected,
                condition,
            }
        }),
    ]
    .spacing(5);
    if let Err(error) = retiling_catalog::condition::evaluate_condition(
        &layers[selected].condition,
        &state.preview_edges,
        &state.edge_variants,
        &state.edge_variant_aliases,
        &state.slot_aliases,
    ) {
        condition_controls = condition_controls.push(
            text(format!("Warning: {error}."))
                .style(text::danger)
                .size(12),
        );
    }

    let has_bg1 = layers
        .iter()
        .any(|layer| layer.background == Background::Bg1);
    let hidden_bg1_note = if has_bg1 && state.main_area().bg_layering == BackgroundLayering::None {
        Some(
            text("BG1 hidden: \"Background layering\" is None.")
                .style(text::danger)
                .size(12),
        )
    } else {
        None
    };

    let map = if state.main_area().world != World::Special
        && get_cloud_world(&state.main_area().name).is_none()
    {
        Some(
            column![
                text("Room map"),
                area_grid_view(state, AreaPosition::Main, true)
            ]
            .spacing(5),
        )
    } else {
        None
    };

    container(
        column![
            row![
                button(text("\u{F64D}").font(iced_fonts::BOOTSTRAP_FONT))
                    .style(button::success)
                    .on_press(Message::AddLayer(AreaPosition::Main)),
                delete,
                button(text("\u{F128}").font(iced_fonts::BOOTSTRAP_FONT)).on_press_maybe(
                    (selected + 1 < layers.len()).then(|| Message::MoveLayer {
                        position: AreaPosition::Main,
                        area_id: area_id.clone(),
                        layer_idx: selected,
                        new_idx: selected + 1,
                    })
                ),
                button(text("\u{F148}").font(iced_fonts::BOOTSTRAP_FONT)).on_press_maybe(
                    (selected > 0).then(|| Message::MoveLayer {
                        position: AreaPosition::Main,
                        area_id: area_id.clone(),
                        layer_idx: selected,
                        new_idx: selected - 1,
                    })
                ),
            ]
            .spacing(5),
            Scrollable::new(list.spacing(5)).height(Length::Fill),
        ]
        .push_maybe(map)
        .push(
            text_input("Layer name", &layers[selected].name).on_input(move |name| {
                Message::RenameLayer {
                    position: AreaPosition::Main,
                    area_id: area_id.clone(),
                    layer_idx: selected,
                    name,
                }
            }),
        )
        .push(pick_list(
            backgrounds,
            Some(layers[selected].background),
            move |background| Message::SetLayerBackground {
                position: AreaPosition::Main,
                area_id: state.main_area_id.clone(),
                layer_idx: selected,
                background,
            },
        ))
        .push_maybe(hidden_bg1_note)
        .push(condition_controls)
        .spacing(10),
    )
    .padding(10)
    .width(260)
    .height(Length::Fill)
    .into()
}

pub fn edge_preview_view(state: &EditorState) -> Element<'_, Message> {
    let mut controls = column![
        checkbox("Preview conditions", state.preview_conditions)
            .on_toggle(Message::SetPreviewConditions),
    ]
    .spacing(10);
    for (idx, (slot, variant)) in state.preview_edges.iter().enumerate() {
        controls = controls.push(
            column![
                text(slot),
                pick_list(
                    state.edge_variants.as_slice(),
                    Some(variant),
                    move |variant| { Message::SelectPreviewEdge(idx, variant) }
                )
                .width(Length::Fill),
            ]
            .spacing(5),
        );
    }
    container(Scrollable::new(controls))
        .padding(10)
        .width(260)
        .height(Length::Fill)
        .into()
}

pub fn entrances_view(state: &EditorState) -> Element<'_, Message> {
    let mut controls = column![text(
        "Click an entrance to inspect it, or drag it to move it in the selected layer."
    )]
    .spacing(10);
    let entrances = state.resolve_visible_entrances();
    let selected = entrances
        .iter()
        .find(|e| Some(e.destination) == state.selected_entrance);
    if let Some(entrance) = selected {
        let layers = &state.main_area().layers;
        let visible = state.get_visible_layers();
        let mut position_layer = "";
        let mut layer_has_override = false;
        for (layer_idx, layer) in layers.iter().enumerate() {
            for e in &layer.entrances {
                if e.destination != entrance.destination {
                    continue;
                }
                if visible.get(layer_idx) == Some(&true) && e.tiles.is_some() {
                    position_layer = &layer.name;
                }
                if layer_idx == state.main_layer_idx {
                    layer_has_override = true;
                }
            }
        }
        let kind = match entrance.kind {
            Some(kind) => format!("{kind:?}"),
            None => "none".to_owned(),
        };
        let door = match entrance.door {
            Some(door) => format!("{door:?}"),
            None => "none".to_owned(),
        };
        let direction = match entrance.direction {
            Some(direction) => format!("{direction:?}"),
            None => "none".to_owned(),
        };
        let exit_offset = match entrance.exit_offset {
            Some([x, y]) => format!("({x}, {y})"),
            None => "none".to_owned(),
        };
        let destination = entrance.destination;
        controls = controls
            .push(text(format!("Destination: ${destination:02X}")))
            .push(text(format!("Kind: {kind}")))
            .push(text(format!("Door: {door}")))
            .push(text(format!("Exit offset: {exit_offset}")))
            .push(text(format!("Direction: {direction}")))
            .push(text(format!("Position from layer: {position_layer}")))
            .push(
                button(text("Remove override in selected layer"))
                    .style(button::danger)
                    .on_press_maybe(layer_has_override.then(|| Message::SetLayerEntrance {
                        area_id: state.main_area_id.clone(),
                        layer_idx: state.main_layer_idx,
                        destination,
                        entrance: None,
                    })),
            );
    }
    container(Scrollable::new(controls))
        .padding(10)
        .width(260)
        .height(Length::Fill)
        .into()
}

pub fn secrets_view(state: &EditorState) -> Element<'_, Message> {
    let mut controls = column![text(
        "Click a tile to choose its secret, or drag a secret to move it in the selected layer."
    )]
    .spacing(10);
    if let Some(tile) = state.selected_secret {
        let layers = &state.main_area().layers;
        let secrets = state.resolve_visible_secrets(usize::MAX);
        let (source_layer, kind) = match secrets.get(&tile) {
            Some(&(layer_idx, kind)) => (layers[layer_idx].name.as_str(), kind),
            None => ("none", SecretKind::None),
        };
        let mut layer_secrets = layers[state.main_layer_idx].secrets.clone();
        layer_secrets.retain(|secret| secret.tile != tile);
        let layer_has_override = layer_secrets.len() < layers[state.main_layer_idx].secrets.len();
        controls = controls
            .push(text(format!("Tile: ({}, {})", tile[0], tile[1])))
            .push(text(format!("Secret from layer: {source_layer}")))
            .push(
                pick_list(SecretKind::ALL, Some(kind), move |kind| {
                    Message::SetLayerSecrets {
                        area_id: state.main_area_id.clone(),
                        layer_idx: state.main_layer_idx,
                        secrets: state.build_changed_secrets(&[(tile, kind)]),
                        selected: Some(tile),
                    }
                })
                .width(Length::Fill),
            )
            .push(
                button(text("Remove override in selected layer"))
                    .style(button::danger)
                    .on_press_maybe(layer_has_override.then(|| Message::SetLayerSecrets {
                        area_id: state.main_area_id.clone(),
                        layer_idx: state.main_layer_idx,
                        secrets: layer_secrets,
                        selected: Some(tile),
                    })),
            );
    }
    container(Scrollable::new(controls))
        .padding(10)
        .width(260)
        .height(Length::Fill)
        .into()
}

pub fn sprites_view(state: &EditorState) -> Element<'_, Message> {
    let layers = &state.main_area().layers;
    let layer = &layers[state.main_layer_idx];
    let mut controls = column![text("Drag a sprite to move it in the selected layer.")].spacing(10);
    if state.main_area().world == World::Light {
        controls = controls.push(
            checkbox(
                "Selected layer differs after Agahnim",
                layer.sprites_after_agahnim.is_some(),
            )
            .on_toggle(|differs| Message::SetLayerSprites {
                area_id: state.main_area_id.clone(),
                layer_idx: state.main_layer_idx,
                sprites: layer.sprites.clone(),
                sprites_after_agahnim: differs.then(|| layer.sprites.clone()),
                selected: state.selected_sprite,
                show_after_agahnim: state.sprites_after_agahnim,
            }),
        );
    }
    if layers.iter().any(|l| l.sprites_after_agahnim.is_some()) {
        let shown = Some(state.sprites_after_agahnim);
        controls = controls
            .push(radio(
                "Before defeating Agahnim",
                false,
                shown,
                Message::ShowSpritesAfterAgahnim,
            ))
            .push(radio(
                "After defeating Agahnim",
                true,
                shown,
                Message::ShowSpritesAfterAgahnim,
            ));
    }
    if let Some(tile) = state.selected_sprite {
        let sprites = state.resolve_visible_sprites(usize::MAX);
        let (source_layer, kind) = match sprites.get(&tile) {
            Some(&(layer_idx, kind)) => (layers[layer_idx].name.as_str(), kind),
            None => ("none", SpriteKind::None),
        };
        let removable = kind != SpriteKind::None
            && !is_sprite_locked(kind)
            && sprites[&tile].0 <= state.main_layer_idx;
        let mut layer_sprites = layer.get_sprites(state.sprites_after_agahnim).to_vec();
        let layer_has_override = layer_sprites
            .iter()
            .any(|sprite| sprite.tile == tile && !is_sprite_locked(sprite.kind));
        layer_sprites.retain(|sprite| sprite.tile != tile);
        controls = controls
            .push(text(format!("Tile: ({}, {})", tile[0], tile[1])))
            .push(text(format!("Sprite: {kind}")))
            .push(text(format!("Sprite from layer: {source_layer}")));
        if is_sprite_locked(kind) {
            controls = controls.push(text("This sprite cannot be moved or removed."));
        }
        controls = controls
            .push(
                button(text("Remove sprite"))
                    .style(button::danger)
                    .on_press_maybe(removable.then(|| {
                        let changed = state.build_changed_sprites(&[(tile, SpriteKind::None)]);
                        set_sprites(state, changed, tile)
                    })),
            )
            .push(
                button(text("Remove override in selected layer"))
                    .style(button::danger)
                    .on_press_maybe(
                        layer_has_override.then(|| set_sprites(state, layer_sprites, tile)),
                    ),
            );
    }
    container(Scrollable::new(controls))
        .padding(10)
        .width(260)
        .height(Length::Fill)
        .into()
}

pub fn add_area_view(name: &str, size: (u8, u8), world: World) -> Element<'_, Message> {
    let world_control: Element<'_, Message> = if let Some(world) = get_cloud_world(name) {
        text(world.to_string()).into()
    } else {
        pick_list(World::ALL, Some(world), Message::SetAddAreaWorld).into()
    };
    let add_area_msg = Message::AddArea {
        name: name.to_owned(),
        size,
        world,
    };
    container(
        column![
            text("Add a new area."),
            row![
                text("Name: ").width(70),
                text_input("", name)
                    .id("AddArea")
                    .on_input(Message::SetAddAreaName)
                    .on_submit(add_area_msg.clone())
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![
                text("Size: ").width(70),
                number_input(&size.0, 1..=8, Message::SetAddAreaSizeX)
                    .width(50)
                    .on_submit(add_area_msg.clone()),
                text(" by "),
                number_input(&size.1, 1..=8, Message::SetAddAreaSizeY)
                    .width(50)
                    .on_submit(add_area_msg.clone()),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![text("World: ").width(70), world_control]
                .spacing(10)
                .align_y(Vertical::Center),
            button(text("Add area"))
                .style(button::success)
                .on_press(add_area_msg.clone()),
        ]
        .spacing(10),
    )
    .width(450)
    .padding(25)
    .style(modal_background_style)
    .into()
}

pub fn edit_area_view(state: &EditorState, name: &str) -> Element<'static, Message> {
    let old_name = state.main_area().name.clone();
    let area_id = state.main_area_id.clone();
    let area = state.main_area();
    let world_control: Element<'static, Message> = if let Some(world) = get_cloud_world(&area.name)
    {
        text(world.to_string()).into()
    } else {
        let area_id = area_id.clone();
        pick_list(World::ALL, Some(area.world), move |value| {
            Message::EditAreaWorld {
                area_id: area_id.clone(),
                value,
            }
        })
        .into()
    };
    let rgb_width = 80;
    let edit_area_msg = Message::EditArea {
        old_name: old_name.clone(),
        new_name: name.to_owned(),
    };
    container(
        column![
            text(format!("Edit area \"{}\"", old_name)),
            row![
                text("Name: ").width(70),
                text_input("", name)
                    .id("EditArea")
                    .on_input(Message::SetEditAreaName)
                    .on_submit(edit_area_msg.clone())
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![text("World: ").width(70), world_control]
                .spacing(10)
                .align_y(Vertical::Center),
            row![text("Background color:")],
            row![
                text("Red"),
                number_input(&area.bg_color[0], 0..=31, Message::EditAreaBGRed).width(rgb_width),
                iced::widget::Space::with_width(10),
                text("Green"),
                number_input(&area.bg_color[1], 0..=31, Message::EditAreaBGGreen).width(rgb_width),
                iced::widget::Space::with_width(10),
                text("Blue"),
                number_input(&area.bg_color[2], 0..=31, Message::EditAreaBGBlue).width(rgb_width),
            ]
            .spacing(5)
            .align_y(iced::alignment::Vertical::Center),
            row![
                text("Background layering:").width(220),
                pick_list(BackgroundLayering::ALL, Some(area.bg_layering), {
                    let area_id = area_id.clone();
                    move |value| Message::EditAreaBGLayering {
                        area_id: area_id.clone(),
                        value,
                    }
                }),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![
                text("Background X camera follow:").width(220),
                pick_list(
                    CAMERA_FOLLOW_OPTIONS,
                    CAMERA_FOLLOW_OPTIONS
                        .iter()
                        .find(|option| option.0 == area.bg_camera_follow_x),
                    {
                        let area_id = area_id.clone();
                        move |value| Message::EditAreaBGCameraFollowX {
                            area_id: area_id.clone(),
                            value: value.0,
                        }
                    },
                ),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![
                text("Background X camera drift:").width(220),
                number_input(
                    &area.bg_camera_drift_x,
                    -512.0..=512.0,
                    Message::EditAreaBGCameraDriftX,
                )
                .width(100),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![
                text("Background Y camera follow:").width(220),
                pick_list(
                    CAMERA_FOLLOW_OPTIONS,
                    CAMERA_FOLLOW_OPTIONS
                        .iter()
                        .find(|option| option.0 == area.bg_camera_follow_y),
                    {
                        let area_id = area_id.clone();
                        move |value| Message::EditAreaBGCameraFollowY {
                            area_id: area_id.clone(),
                            value: value.0,
                        }
                    },
                ),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![
                text("Background Y camera drift:").width(220),
                number_input(
                    &area.bg_camera_drift_y,
                    -512.0..=512.0,
                    Message::EditAreaBGCameraDriftY,
                )
                .width(100),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![
                button(text("Edit area")).on_press(edit_area_msg.clone()),
                Space::with_width(Length::Fill),
                button(text("Delete area"))
                    .style(button::danger)
                    .on_press(Message::DeleteAreaDialogue),
            ],
        ]
        .spacing(15),
    )
    .width(450)
    .padding(25)
    .style(modal_background_style)
    .into()
}

pub fn delete_area_view(state: &EditorState) -> Element<'_, Message> {
    let name = state.main_area().name.clone();
    container(
        column![
            text(format!("Delete area \"{}\"?", name)),
            text("This will delete the area across all themes."),
            text("This action cannot be undone."),
            button(text("Delete area"))
                .style(button::danger)
                .on_press(Message::DeleteArea(name.clone())),
        ]
        .spacing(10),
    )
    .width(450)
    .padding(25)
    .style(modal_background_style)
    .into()
}

pub fn add_theme_view(name: &str) -> Element<'_, Message> {
    container(
        column![
            text("Add a new theme."),
            row![
                text("Name: ").width(70),
                text_input("", name)
                    .id("AddTheme")
                    .on_input(Message::SetAddThemeName)
                    .on_submit(Message::AddTheme(name.to_owned()))
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            button(text("Add theme"))
                .style(button::success)
                .on_press(Message::AddTheme(name.to_owned())),
        ]
        .spacing(10),
    )
    .width(450)
    .padding(25)
    .style(modal_background_style)
    .into()
}

pub fn rename_theme_view(state: &EditorState, name: &str) -> Element<'static, Message> {
    let old_name = state.main_area().theme.clone();
    let rename_msg = Message::RenameTheme {
        old_name: old_name.clone(),
        new_name: name.to_owned(),
    };
    container(
        column![
            text(format!("Rename theme \"{}\"", old_name)),
            row![
                text("Name: ").width(70),
                text_input("", name)
                    .id("RenameTheme")
                    .on_input(Message::SetRenameThemeName)
                    .on_submit(rename_msg.clone())
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            row![
                button(text("Rename theme")).on_press(rename_msg.clone()),
                Space::with_width(Length::Fill),
                button(text("Delete theme"))
                    .style(button::danger)
                    .on_press(Message::DeleteThemeDialogue),
            ],
        ]
        .spacing(10),
    )
    .width(450)
    .padding(25)
    .style(modal_background_style)
    .into()
}

pub fn delete_theme_view(state: &EditorState) -> Element<'_, Message> {
    let theme = state.main_area().theme.clone();
    container(
        column![
            text(format!("Delete theme \"{}\"?", theme)),
            text("This will delete the theme across all areas."),
            text("This action cannot be undone."),
            button(text("Delete theme"))
                .style(button::danger)
                .on_press(Message::DeleteTheme(theme.clone())),
        ]
        .spacing(10),
    )
    .width(450)
    .padding(25)
    .style(modal_background_style)
    .into()
}
