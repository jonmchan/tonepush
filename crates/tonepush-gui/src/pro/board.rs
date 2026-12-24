//! The StompStation PRO's chain on the board (docs/design/redesign-2026-10-01,
//! screen 09): the pedal's blocks drawn as the same tiles as an HX's, between
//! its input and output jacks.
//!
//! Firmware 2.x describes its chain in a router, which `routing` draws and
//! edits. Firmware 1.5.12 has none: one chain of twelve blocks, each always
//! in its place, which this module draws in the order the schema lists them,
//! with no free positions and no locks: every block can be turned off, none
//! can be moved. That chain is read from the schema rather than written down
//! here, so a firmware that lists other blocks gets them as ordinary tiles,
//! named from the schema.

use egui::{Pos2, Rect, Sense, Ui, Vec2};

use super::*;
use crate::board::{self, Geometry, TileLook, Wire, JACK};
use crate::shell;
use crate::theme::{Icon, Tier};

/// One block of the chain as its tile shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProTile {
    pub(crate) group: String,
    pub(crate) name: String,
    /// What it holds: its model, capture or mode, or what kind it is.
    pub(crate) caption: String,
    pub(crate) category: &'static str,
    pub(crate) on: bool,
}

/// The chain's blocks, in the order the pedal lists them.
pub(crate) fn chain_tiles(snapshot: &Snapshot) -> Vec<ProTile> {
    app_groups(snapshot)
        .into_iter()
        .map(|group| ProTile {
            name: tile_name(&group),
            caption: block_model_name(snapshot, &group)
                .unwrap_or_else(|| tile_caption(&group).to_owned()),
            category: group_category(&group),
            on: block_enabled(snapshot, &group),
            group,
        })
        .collect()
}

/// A block's name as short as the pedal's own screen keeps it.
pub(crate) fn tile_name(group: &str) -> String {
    match group {
        "gate" => "Gate",
        "exp" => "Wah",
        "comp" => "Comp",
        "mod" => "Mod",
        "ir" => "IR",
        // Firmware 2.x's blocks: the second of a kind is numbered, as the
        // pedal lists two delays, two reverbs and two EQs.
        "flanger" => "Flanger",
        "chorus" => "Chorus",
        "eq2" => "EQ 2",
        "crossover" => "Crossover",
        "delay2" => "Delay 2",
        "reverb2" => "Reverb 2",
        "pickup" => "Pickup Sim",
        "pitch_time" => "Pitch Time",
        "dyna_comp" => "Dynamic Comp",
        "parametric_eq" => "Parametric EQ",
        "dtchr" => "Detune Chorus",
        "rotary" => "Rotary",
        _ => return friendly_group(group),
    }
    .to_owned()
}

/// What a tile says under its name when its block has no model or mode.
fn tile_caption(group: &str) -> &'static str {
    match group {
        "gate" => "Noise gate",
        "exp" => "Expression",
        _ => "",
    }
}

/// Whether the firmware keeps every block in one fixed order, as 1.5.12
/// does.
pub(crate) fn fixed_order(snapshot: &Snapshot) -> bool {
    snapshot.identity.version.starts_with("1.")
}

/// Where everything on the board sits.
#[derive(Debug)]
pub(crate) struct Laid {
    pub(crate) input: Pos2,
    pub(crate) output: Pos2,
    pub(crate) tiles: Vec<Rect>,
    /// The tiles' width.
    pub(crate) tile: f32,
    /// The content's width, padding included.
    pub(crate) width: f32,
    /// Whether even the narrowest tiles do not fit, so the board scrolls.
    pub(crate) overflow: bool,
}

/// The input jack, `count` tiles and the output jack along one line, the
/// tiles as wide as fills `width` between their limits, centred when they
/// stop short of it.
pub(crate) fn lay_out(count: usize, left: f32, top: f32, width: f32, g: &Geometry) -> Laid {
    let available = width - 2.0 * g.pad;
    let fixed = 2.0 * g.endpoint + (count as f32 + 1.0) * g.wire;
    let (tile, overflow) = board::tile_width(available, fixed, count as f32, g);
    let natural = fixed + count as f32 * tile;
    let start = left + g.pad + ((available - natural) / 2.0).max(0.0);
    let main = top + g.tile_height / 2.0;
    let mut x = start + g.endpoint + g.wire;
    let mut tiles = Vec::with_capacity(count);
    for _ in 0..count {
        tiles.push(Rect::from_min_size(
            Pos2::new(x, top),
            Vec2::new(tile, g.tile_height),
        ));
        x += tile + g.wire;
    }
    Laid {
        input: Pos2::new(start + g.endpoint / 2.0, main),
        output: Pos2::new(x + g.endpoint / 2.0, main),
        tiles,
        tile,
        width: natural + 2.0 * g.pad,
        overflow,
    }
}

/// How tall the board is for a snapshot's chain: one row of tiles, or as
/// many lanes as a 2.x chain's deepest parallel bank stacks.
pub(crate) fn board_height(snapshot: &Snapshot, tier: Tier) -> f32 {
    match routing::Chain::of(snapshot) {
        Some(chain) => {
            let lanes = chain
                .router()
                .stages()
                .iter()
                .map(|stage| stage.len())
                .max()
                .unwrap_or(1);
            routing::board_height(&routing::geometry(tier).0, lanes)
        }
        None => {
            let g = Geometry::pro(tier);
            g.top + g.tile_height + g.bottom
        }
    }
}

impl Panel {
    /// The board under the deck: the chain on its dotted surface, a click
    /// on a tile or a jack choosing what the pane shows.
    pub(super) fn board(&mut self, root: &mut Ui, snapshot: &Snapshot, tier: Tier) {
        let g = Geometry::pro(tier);
        // A bank deep enough to crowd the pane out scrolls instead.
        let room = (root.available_height() * 0.6).max(g.top + g.tile_height + g.bottom);
        let height = board_height(snapshot, tier).min(room);
        let mut notch = None;
        let panel = egui::Panel::top("pro-board")
            .exact_size(height)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::bg_deep()))
            .show(root, |ui| {
                notch = self.draw_board(ui, snapshot, &g, tier, true);
            });
        self.board_rect = Some(panel.response.rect);
        board::board_edge(root, panel.response.rect, notch);
    }

    /// The chain drawn into `ui`: with `live`, its tiles and jacks choose
    /// what the pane shows, and a 2.x chain's positions can be edited.
    /// Returns where the notch under the chosen one goes.
    pub(super) fn draw_board(
        &mut self,
        ui: &mut Ui,
        snapshot: &Snapshot,
        g: &Geometry,
        tier: Tier,
        live: bool,
    ) -> Option<f32> {
        self.chain_stops.clear();
        if let Some(chain) = routing::Chain::of(snapshot) {
            let notch = self.draw_route(ui, snapshot, &chain, tier, live);
            self.order_chain_stops(&chain_walk(Some(&chain), snapshot));
            return notch;
        }
        let rect = ui.max_rect();
        theme::paint::dots(ui.painter(), rect, theme::dot());
        let tiles = chain_tiles(snapshot);

        // The header: how many blocks, and that their order is the pedal's.
        let header_y = rect.top() + 20.0;
        let mut x = rect.left() + 20.0;
        let mut parts = vec![
            (tiles.len().to_string(), true, false),
            (
                if tiles.len() == 1 {
                    " block"
                } else {
                    " blocks"
                }
                .to_owned(),
                false,
                false,
            ),
        ];
        if fixed_order(snapshot) {
            parts.push(("in the pedal's fixed order".to_owned(), false, true));
        }
        for (text, strong, dot) in parts {
            if dot {
                x += 6.0;
                let dot = shell::galley(ui, "·", theme::regular(11.5), theme::faint());
                shell::paint_line(ui, dot, x, header_y);
                x += 12.0;
            }
            let galley = shell::galley(
                ui,
                text,
                if strong {
                    theme::semibold(11.5)
                } else {
                    theme::regular(11.5)
                },
                if strong {
                    theme::text_soft()
                } else {
                    theme::muted()
                },
            );
            let width = galley.size().x;
            shell::paint_line(ui, galley, x, header_y);
            x += width;
        }
        if let Some(shown) = &self.hearing {
            shell::paint_hearing_note(ui, x, header_y, &shown.board_note());
            shell::paint_hearing_rule(ui, rect);
        }

        let measured = lay_out(tiles.len(), 0.0, 0.0, rect.width(), g);
        let content_width = measured.width.max(rect.width());
        let compact = measured.tile < 66.0;
        let large = tier == Tier::L;
        let sense = if live { Sense::click() } else { Sense::hover() };
        let mut pick = None;
        let mut bypass = None;
        let mut notch = None;
        let output = egui::ScrollArea::horizontal()
            .id_salt("pro-board-scroll")
            .auto_shrink([false, false])
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: egui::scroll_area::DragScroll::Never,
                ..Default::default()
            })
            .show(ui, |ui| {
                let content = Rect::from_min_size(
                    Pos2::new(ui.max_rect().left(), rect.top()),
                    Vec2::new(content_width, rect.height()),
                );
                ui.allocate_rect(content, Sense::hover());
                let laid = lay_out(
                    tiles.len(),
                    content.left(),
                    content.top() + g.top,
                    content_width,
                    g,
                );
                // The wire, under everything it passes through.
                board::paint_wire(
                    ui,
                    Wire::Straight([
                        Pos2::new(laid.input.x + JACK, laid.input.y),
                        Pos2::new(laid.output.x - JACK, laid.output.y),
                    ]),
                    false,
                    theme::wire(),
                );
                for (centre, input, group) in [
                    (laid.input, true, INPUT_GROUP),
                    (laid.output, false, "output"),
                ] {
                    let hit = Rect::from_center_size(centre, Vec2::splat(2.0 * JACK + 6.0));
                    let response = ui
                        .interact(hit, ui.scope_id().with(("pro-jack", input)), sense)
                        .on_hover_text(if input {
                            "The input: its level and the pickup it expects"
                        } else {
                            "The output: the preset's level and tempo"
                        });
                    let selected = live && self.selected_group == group;
                    crate::a11y::option(
                        &response,
                        if input { "Input" } else { "Output" },
                        selected,
                    );
                    crate::a11y::focus_ring(ui, &response);
                    if live {
                        self.remember_chain_stop(group, response.id);
                    }
                    if selected {
                        notch = Some(centre.x);
                    }
                    board::paint_jack(ui, centre, input, selected, response.hovered(), None);
                    if response.clicked() || response.has_focus() {
                        pick = Some(group.to_owned());
                    }
                }
                for (index, (tile, place)) in tiles.iter().zip(&laid.tiles).enumerate() {
                    let response =
                        ui.interact(*place, ui.scope_id().with(("pro-tile", &tile.group)), sense);
                    let selected = live && self.selected_group == tile.group;
                    if selected {
                        notch = Some(place.center().x);
                    }
                    board::paint_tile(
                        ui,
                        *place,
                        &TileLook {
                            name: &tile.name,
                            caption: &tile.caption,
                            colour: theme::category_colour(tile.category),
                            drawing: theme::category_icon(tile.category),
                            on: tile.on,
                            selected,
                            hovered: response.hovered() && live,
                            highlight: None,
                            trying: false,
                            compact,
                            large,
                            snapshot: false,
                            drivers: &[],
                            plain_caption: true,
                            locked: false,
                        },
                    );
                    let hover = match (tile.caption.is_empty(), tile.on) {
                        (true, true) => tile.name.clone(),
                        (true, false) => format!("{}, off", tile.name),
                        (false, true) => format!("{}: {}", tile.name, tile.caption),
                        (false, false) => format!("{}: {}, off", tile.name, tile.caption),
                    };
                    crate::a11y::option(
                        &response,
                        linear_stop_name(index, tiles.len(), &tile.name, &tile.caption, tile.on),
                        selected,
                    );
                    crate::a11y::focus_ring(ui, &response);
                    if live {
                        self.remember_chain_stop(&tile.group, response.id);
                    }
                    let focused = response.has_focus();
                    let activated = crate::a11y::activated(&response);
                    if response.on_hover_text(hover).clicked() || focused {
                        pick = Some(tile.group.clone());
                    }
                    if live && activated {
                        bypass = Some(tile.group.clone());
                    }
                }
            });
        // Wider than the window: the right edge fades, and says so.
        let scrolled = output.state.clamped_offset().x;
        let shown = output.inner_rect;
        if measured.overflow && scrolled + shown.width() < output.content_size.x - 1.0 {
            let fade = Rect::from_min_max(Pos2::new(shown.right() - 64.0, shown.top()), shown.max);
            board::horizontal_fade(ui, fade);
            theme::paint_icon(
                ui,
                Icon::ChevronRight,
                Pos2::new(shown.right() - 18.0, shown.center().y),
                16.0,
                theme::muted(),
            );
        }
        if let Some(group) = pick {
            if group != self.selected_group {
                self.typing = None;
            }
            self.selected_group = group;
            self.search.clear();
        }
        if let Some(group) = bypass {
            if let Some(said) = self.toggle_block(&group) {
                self.announce = Some(said);
            }
        }
        let groups: Vec<String> = tiles.iter().map(|tile| tile.group.clone()).collect();
        self.order_chain_stops(&chain_walk_groups(&groups));
        notch.map(|x| x - scrolled)
    }

    pub(super) fn remember_chain_stop(&mut self, key: impl Into<String>, id: egui::Id) {
        let key = key.into();
        if !self.chain_stops.iter().any(|(known, _)| known == &key) {
            self.chain_stops.push((key, id));
        }
    }

    fn order_chain_stops(&mut self, keys: &[String]) {
        let mut ids = std::collections::HashMap::new();
        for (key, id) in self.chain_stops.drain(..) {
            ids.entry(key).or_insert(id);
        }
        for key in keys {
            if let Some(id) = ids.remove(key) {
                self.chain_stops.push((key.clone(), id));
            }
        }
    }

    /// Keys while a PRO chain stop has the keyboard.
    pub(crate) fn chain_keys(&mut self, ctx: &egui::Context) {
        if ctx.any_popup_open() {
            return;
        }
        let hear = ctx.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
                egui::Key::H,
            ))
        });
        if hear {
            self.announce = Some(self.chain_summary());
        }
        let Some(focused) = ctx.memory(|memory| memory.focused()) else {
            return;
        };
        let Some(at) = self.chain_stops.iter().position(|(_, id)| *id == focused) else {
            return;
        };
        let group = self.chain_stops[at].0.clone();
        self.choose_chain_stop(group.clone());
        if ctx.input_mut(|input| {
            input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                || input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
        }) {
            self.open_controls = true;
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
            if let Some(said) = self.toggle_block(&group) {
                self.announce = Some(said);
            }
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Home)) {
            self.focus_pro_stop(ctx, 0);
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::End)) {
            let last = self.chain_stops.len().saturating_sub(1);
            self.focus_pro_stop(ctx, last);
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::W)) {
            self.announce = Some(self.nearby_pro_summary(at));
            return;
        }
        if ctx.input_mut(|input| {
            input.consume_key(egui::Modifiers::NONE, egui::Key::Insert)
                || input.consume_key(egui::Modifiers::NONE, egui::Key::A)
        }) {
            self.add_on_pro_stop(&group);
            return;
        }
        let step = ctx.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                1
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                -1
            } else {
                0
            }
        });
        if step != 0 {
            let next = (at as i32 + step).clamp(0, self.chain_stops.len() as i32 - 1) as usize;
            let (next_group, id) = self.chain_stops[next].clone();
            ctx.memory_mut(|memory| memory.request_focus(id));
            self.choose_chain_stop(next_group);
            return;
        }
        let lane_step = ctx.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                1
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                -1
            } else {
                0
            }
        });
        if lane_step != 0 {
            if let Some(next_group) = self.lane_neighbour(&group, lane_step) {
                if let Some((_, id)) = self
                    .chain_stops
                    .iter()
                    .find(|(found, _)| found == &next_group)
                {
                    let id = *id;
                    ctx.memory_mut(|memory| memory.request_focus(id));
                }
                self.choose_chain_stop(next_group);
            } else {
                self.announce = Some(if lane_step < 0 {
                    "No lane above this stop".into()
                } else {
                    "No lane below this stop".into()
                });
            }
        }
    }

    pub(crate) fn choose_chain_stop(&mut self, group: String) {
        if group != self.selected_group {
            self.typing = None;
            self.search.clear();
            self.picking = None;
        }
        self.selected_group = group;
    }

    fn lane_neighbour(&self, group: &str, direction: i32) -> Option<String> {
        let snapshot = self.snapshot.as_ref()?;
        let chain = routing::Chain::of(snapshot)?;
        let position = chain.position_of(group).or_else(|| empty_position(group))?;
        let bank = chain.router().bank(position);
        if bank.len() <= 1 {
            return None;
        }
        let at = position as i32 + direction;
        if at >= bank.start as i32 && at < bank.end as i32 {
            let at = at as usize;
            return Some(
                chain
                    .held(at)
                    .map(|block| block.group.clone())
                    .unwrap_or_else(|| empty_key(at)),
            );
        }
        None
    }

    fn focus_pro_stop(&mut self, ctx: &egui::Context, at: usize) {
        let Some((group, id)) = self.chain_stops.get(at).cloned() else {
            return;
        };
        ctx.memory_mut(|memory| memory.request_focus(id));
        self.choose_chain_stop(group);
    }

    fn nearby_pro_summary(&self, at: usize) -> String {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return "No chain loaded".into();
        };
        let name = |group: &str| match routing::Chain::of(snapshot) {
            Some(chain) => pro_stop_name(snapshot, &chain, group),
            None if group == INPUT_GROUP => "Input".into(),
            None if group == "output" => "Output".into(),
            None => {
                let tiles = chain_tiles(snapshot);
                tiles
                    .iter()
                    .position(|tile| tile.group == group)
                    .map(|index| {
                        linear_stop_name(
                            index,
                            tiles.len(),
                            &tiles[index].name,
                            &tiles[index].caption,
                            tiles[index].on,
                        )
                    })
                    .unwrap_or_else(|| tile_name(group))
            }
        };
        let mut parts = vec![name(&self.chain_stops[at].0)];
        if at > 0 {
            parts.push(format!("before it, {}", name(&self.chain_stops[at - 1].0)));
        }
        if at + 1 < self.chain_stops.len() {
            parts.push(format!("after it, {}", name(&self.chain_stops[at + 1].0)));
        }
        parts.join(". ")
    }

    fn add_on_pro_stop(&mut self, group: &str) {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let Some(chain) = routing::Chain::of(snapshot) else {
            self.announce = Some("This firmware's chain is fixed".into());
            return;
        };
        let Some(position) = empty_position(group).or_else(|| chain.position_of(group)) else {
            self.announce = Some("Choose an empty position, then Insert to add".into());
            return;
        };
        if chain.held(position).is_some() && empty_position(group).is_none() {
            self.announce = Some(
                "This position holds a block. Move to an empty position, then Insert to add".into(),
            );
            return;
        }
        self.picking = Some(routing::Picking {
            position,
            replacing: None,
            category: None,
        });
        self.announce = Some(format!("Add a block at position {}", position + 1));
    }

    pub(crate) fn chain_has_focus(&self, id: egui::Id) -> bool {
        self.chain_stops.iter().any(|(_, stop)| *stop == id)
    }

    fn chain_summary(&self) -> String {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return "No chain loaded".into();
        };
        let mut parts = vec!["Input".to_owned()];
        match routing::Chain::of(snapshot) {
            Some(chain) => {
                for group in chain_walk(Some(&chain), snapshot)
                    .into_iter()
                    .skip(1)
                    .take_while(|group| group != "output")
                {
                    parts.push(pro_stop_name(snapshot, &chain, &group));
                }
            }
            None => {
                let tiles = chain_tiles(snapshot);
                let total = tiles.len();
                for (index, tile) in tiles.iter().enumerate() {
                    parts.push(linear_stop_name(
                        index,
                        total,
                        &tile.name,
                        &tile.caption,
                        tile.on,
                    ));
                }
            }
        }
        parts.push("Output".to_owned());
        parts.join(". ")
    }
}

/// Input, each block the signal meets, then output.
fn chain_walk(chain: Option<&routing::Chain>, snapshot: &Snapshot) -> Vec<String> {
    let groups: Vec<String> = match chain {
        Some(chain) => (0..chain.positions())
            .map(|position| {
                chain
                    .held(position)
                    .map(|block| block.group.clone())
                    .unwrap_or_else(|| empty_key(position))
            })
            .collect(),
        None => chain_tiles(snapshot)
            .into_iter()
            .map(|tile| tile.group)
            .collect(),
    };
    chain_walk_groups(&groups)
}

fn chain_walk_groups(groups: &[String]) -> Vec<String> {
    let mut keys = vec![INPUT_GROUP.to_owned()];
    keys.extend(groups.iter().cloned());
    keys.push("output".to_owned());
    keys
}

fn empty_key(position: usize) -> String {
    format!("empty:{position}")
}

fn empty_position(group: &str) -> Option<usize> {
    group.strip_prefix("empty:")?.parse().ok()
}

fn linear_stop_name(index: usize, total: usize, name: &str, caption: &str, on: bool) -> String {
    let mut spoken = name.to_owned();
    if !caption.is_empty() {
        spoken.push_str(&format!(", {caption}"));
    }
    spoken.push_str(&format!(", {} of {total}", index + 1));
    spoken.push_str(if on { ", on" } else { ", off" });
    spoken
}

fn pro_stop_name(snapshot: &Snapshot, chain: &routing::Chain, group: &str) -> String {
    if group == INPUT_GROUP {
        return "Input".into();
    }
    if group == "output" {
        return "Output".into();
    }
    if let Some(position) = empty_position(group) {
        return format!(
            "Position {} is empty, Insert to add, {} of {}",
            position + 1,
            position + 1,
            chain.positions()
        );
    }
    let name = tile_name(group);
    let caption =
        block_model_name(snapshot, group).unwrap_or_else(|| tile_caption(group).to_owned());
    let on = block_enabled(snapshot, group);
    let mut spoken = name;
    if !caption.is_empty() {
        spoken.push_str(&format!(", {caption}"));
    }
    spoken.push_str(if on { ", on" } else { ", off" });
    if let Some(position) = chain.position_of(group) {
        spoken.push_str(&format!(", {} of {}", position + 1, chain.positions()));
        let bank = chain.router().bank(position);
        if bank.len() > 1 {
            spoken.push_str(&format!(
                ", parallel bank, branch {}",
                position - bank.start + 1
            ));
        }
    }
    spoken
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pedal's twelve blocks fill the board beside the sidebar at the
    /// reference size, and scroll rather than squeeze on a narrow one.
    #[test]
    fn the_whole_chain_fits_the_reference_board() {
        let g = Geometry::pro(Tier::M);
        let laid = lay_out(12, 0.0, 0.0, 1048.0, &g);
        assert!(!laid.overflow);
        assert!(laid.tile >= 68.0 && laid.tile <= 112.0, "{}", laid.tile);
        assert!(laid.input.x + JACK < laid.tiles[0].left());
        assert!(laid.tiles[11].right() < laid.output.x - JACK);
        assert!(laid.output.x + g.endpoint / 2.0 <= 1048.0 - g.pad + 0.5);
        for pair in laid.tiles.windows(2) {
            assert_eq!(pair[1].left() - pair[0].right(), g.wire);
        }

        let narrow = lay_out(12, 0.0, 0.0, 808.0, &Geometry::pro(Tier::S));
        assert!(narrow.overflow);
        assert_eq!(narrow.tile, 64.0);
        assert!(narrow.width > 808.0);
    }

    /// Few blocks sit in the middle of the board at their widest.
    #[test]
    fn a_short_chain_is_centred() {
        let g = Geometry::pro(Tier::L);
        let laid = lay_out(3, 0.0, 0.0, 2288.0, &g);
        assert_eq!(laid.tile, g.max_tile);
        let left_room = laid.input.x - g.endpoint / 2.0;
        let right_room = 2288.0 - (laid.output.x + g.endpoint / 2.0);
        assert!((left_room - right_room).abs() < 1.0);
    }

    #[test]
    fn tiles_are_named_as_the_pedal_names_its_blocks() {
        assert_eq!(tile_name("gate"), "Gate");
        assert_eq!(tile_name("exp"), "Wah");
        assert_eq!(tile_name("mod_pre"), "Pre Mod");
        assert_eq!(tile_name("amp"), "Amp");
        assert_eq!(tile_name("chorus2"), "Chorus2");
        // Firmware 2.x's own blocks, the second of a kind numbered.
        assert_eq!(tile_name("delay2"), "Delay 2");
        assert_eq!(tile_name("eq2"), "EQ 2");
        assert_eq!(tile_name("dtchr"), "Detune Chorus");
        assert_eq!(tile_name("pickup"), "Pickup Sim");
    }

    /// The board is as tall as a 2.x chain's deepest bank, and 1.5.12's one
    /// row as it was.
    #[test]
    fn the_board_is_as_tall_as_the_chain_it_draws() {
        use super::super::demo::{snapshot_2x, DemoChain};
        let g = Geometry::pro(Tier::M);
        let row = g.top + g.tile_height + g.bottom;
        let mut panel = Panel::new(egui::Context::default());
        panel.show_demo();
        assert_eq!(board_height(panel.snapshot.as_ref().unwrap(), Tier::M), row);
        assert_eq!(
            board_height(&snapshot_2x(&DemoChain::Default), Tier::M),
            row
        );
        assert_eq!(
            board_height(&snapshot_2x(&DemoChain::ThreeWay), Tier::M),
            row + 2.0 * g.lane_pitch()
        );
    }

    /// Left and Right walk the PRO chain from the input, through each block
    /// the signal meets, to the output.
    #[test]
    fn a_pro_chain_is_walked_from_the_input_to_the_output() {
        use super::super::demo::{snapshot_2x, DemoChain};
        let mut panel = Panel::new(egui::Context::default());
        panel.show_demo();
        let linear = panel.snapshot.as_ref().expect("demo snapshot");
        let walked = chain_walk(None, linear);
        assert_eq!(walked.first().map(String::as_str), Some(INPUT_GROUP));
        assert_eq!(walked.last().map(String::as_str), Some("output"));
        assert_eq!(
            &walked[1..walked.len() - 1],
            chain_tiles(linear)
                .iter()
                .map(|tile| tile.group.as_str())
                .collect::<Vec<_>>()
                .as_slice()
        );

        let routed = snapshot_2x(&DemoChain::ThreeWay);
        let chain = routing::Chain::of(&routed).expect("2.x chain");
        let walked = chain_walk(Some(&chain), &routed);
        assert_eq!(walked.first().map(String::as_str), Some(INPUT_GROUP));
        assert_eq!(walked.last().map(String::as_str), Some("output"));
        let expected: Vec<String> = (0..chain.positions())
            .map(|position| {
                chain
                    .held(position)
                    .map(|block| block.group.clone())
                    .unwrap_or_else(|| empty_key(position))
            })
            .collect();
        assert_eq!(&walked[1..walked.len() - 1], expected.as_slice());
    }
}
