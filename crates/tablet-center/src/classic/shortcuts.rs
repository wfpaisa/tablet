//! Shortcut settings, shared radial/grid rendering and gesture illustrations.
use super::devices;
use crate::theme::{devices_layout as d, pen_layout as p, radial as ring, shortcuts_layout as s};
use crate::{
    i18n::Locale,
    theme as t,
    widgets::{click, rect, text},
};
use egui::{pos2, vec2, Align2, Rect, Stroke, StrokeKind, Ui};
use tablet_config::{Config, KeyAction, MenuItem, OnScreen, Shortcut, ShortcutSettings};
// Share the daemon's motion filter without opening the tablet or its socket.
#[rustfmt::skip]
#[path = "../../../tabletd/src/pan.rs"]
mod pan;
pub const PAGES: [(&str, &str); 11] = [
    ("", "Start"),
    ("express-menu", "Express menu"),
    ("radial-menu", "Radial menu"),
    ("app-shortcuts", "App shortcuts"),
    ("keypad", "Keypad"),
    ("pan-scroll", "Pan/Scroll"),
    ("pan-scroll-legacy", "Pan/Scroll (Legacy)"),
    ("pan-zoom", "Pan/Zoom"),
    ("scroll", "Scroll"),
    ("wheel", "Wheel"),
    ("zoom", "Zoom"),
];
#[derive(Default)]
pub struct State {
    pub page: usize,
    pub actions: devices::State,
    pub scroll: f32,
    pub sidebar_scroll: f32,
    preview: Preview,
    collapsed: [bool; 3],
}
pub fn menu(settings: &ShortcutSettings, key: Shortcut) -> &OnScreen {
    match key {
        Shortcut::ExpressMenu => &settings.express_menu,
        Shortcut::RadialMenu => &settings.radial_menu,
        Shortcut::AppShortcuts => &settings.app_shortcuts,
        Shortcut::Keypad => &settings.keypad,
    }
}
pub fn menu_mut(settings: &mut ShortcutSettings, key: Shortcut) -> &mut OnScreen {
    match key {
        Shortcut::ExpressMenu => &mut settings.express_menu,
        Shortcut::RadialMenu => &mut settings.radial_menu,
        Shortcut::AppShortcuts => &mut settings.app_shortcuts,
        Shortcut::Keypad => &mut settings.keypad,
    }
}
pub fn key(page: usize) -> Option<Shortcut> {
    [
        Shortcut::ExpressMenu,
        Shortcut::RadialMenu,
        Shortcut::AppShortcuts,
        Shortcut::Keypad,
    ]
    .get(page.checked_sub(1)?)
    .copied()
}
pub fn title(key: Shortcut) -> &'static str {
    match key {
        Shortcut::ExpressMenu => "Express menu",
        Shortcut::RadialMenu => "Radial menu",
        Shortcut::AppShortcuts => "App shortcuts",
        Shortcut::Keypad => "Keypad",
    }
}
fn icon(ui: &Ui, name: &str, r: Rect, color: egui::Color32) {
    let source = match name {
        "home" | "gesture" | "close" => crate::icons::source(name),
        _ => devices::action_icon(name),
    };
    egui::Image::new(source).tint(color).paint_at(ui, r);
}
/// Shortcut pages under the sidebar switch, scrolling above the footer.
pub fn sidebar(width: f32, ui: &mut Ui, l: &Locale, state: &mut State) {
    let height = crate::widgets::view(ui).bottom() - crate::theme::sidebar_layout::FOOTER;
    let clip = rect(d::PX_1, t::HEADER, width - d::PX_1, height - t::HEADER);
    if crate::widgets::contains_pointer(ui, clip) {
        state.sidebar_scroll -= crate::widgets::page_wheel(ui);
    }
    let mut y = d::PX_126;
    let group_gap = if height < s::COMPACT_NAV_HEIGHT {
        d::PX_6
    } else {
        s::GROUP_SPACE
    };
    let mut collapsed = false;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(clip));
    child.set_clip_rect(clip);
    let ui = &mut child;
    for (i, (_, label)) in PAGES.iter().enumerate() {
        if let Some(group) = match i {
            1 => Some("Radial menus"),
            3 => Some("Grid panels"),
            5 => Some("Pen gestures"),
            _ => None,
        } {
            let section = (i - 1) / 2;
            y += group_gap + d::PX_12;
            let top = y - state.sidebar_scroll;
            let header = rect(d::PX_13, top, width - d::PX_26, d::PX_26);
            if click(ui, header, ("category", i), &l.t(group)).clicked() {
                state.collapsed[section] = !state.collapsed[section];
            }
            collapsed = state.collapsed[section];
            y += d::PX_26;
            let arrow = if collapsed {
                vec![
                    pos2(d::PX_22, top + d::PX_8),
                    pos2(d::PX_25, top + d::PX_10),
                    pos2(d::PX_22, top + d::PX_14),
                ]
            } else {
                vec![
                    pos2(d::PX_22, top + d::PX_10),
                    pos2(d::PX_24, top + d::PX_12),
                    pos2(d::PX_26, top + d::PX_10),
                ]
            };
            ui.painter()
                .add(egui::Shape::line(arrow, Stroke::new(t::BORDER, t::MUTED)));
            ui.painter().text(
                pos2(d::PX_38, top + d::PX_3),
                Align2::LEFT_TOP,
                l.t(group),
                t::semibold(d::PX_13),
                t::MUTED,
            );
        }
        if collapsed {
            continue;
        }
        let height = if i == 6 { d::PX_60 } else { d::PX_40 };
        let row_top = y - state.sidebar_scroll;
        y += height + d::PX_2;
        let y = row_top;
        let r = rect(d::PX_13, y, width - d::PX_26, height);
        let response = click(ui, r, ("shortcut-page", i), label);
        if i != state.page && response.hovered() {
            ui.painter()
                .rect_filled(r, t::RADIUS, t::interaction::WHITE_6);
        }
        if i == state.page {
            ui.painter().rect_filled(r, t::RADIUS, t::ACCENT);
        }
        let name = match i {
            0 => "home",
            1 | 2 => "express_menu",
            3 => "app_shortcuts",
            4 => "keypad",
            5 => "pan_scroll",
            7 => "pan_zoom",
            8 => "scroll",
            9 => "middle_click",
            10 => "zoom",
            _ => "gesture",
        };
        icon(
            ui,
            name,
            rect(d::PX_25, y + (height - d::PX_22) / 2., d::PX_22, d::PX_22),
            t::TEXT,
        );
        let left = d::PX_59;
        let size = if i == 0 { d::PX_16 } else { d::PX_15 };
        let width = r.right() - left - t::sidebar_layout::LABEL_PAD;
        let label = l.t(label);
        let label = if i == 6 {
            label.replace(" (", "\n(")
        } else {
            label
        };
        if label.contains('\n')
            && label
                .lines()
                .all(|line| crate::widgets::text_width(ui, line, size) <= width)
        {
            for (line_index, line) in label.lines().enumerate() {
                text(
                    ui,
                    left,
                    y + d::PX_10 + line_index as f32 * d::PX_21,
                    line,
                    size,
                    t::TEXT,
                );
            }
        } else {
            crate::widgets::fit_text(
                ui,
                pos2(left, y + d::PX_10),
                &label,
                size,
                width,
                r,
                t::TEXT,
            );
        }
        if response.clicked() {
            state.page = i;
            state.actions.selected = None;
            state.scroll = 0.;
        }
    }
    let max_scroll = (y + d::PX_12 - height).max(0.);
    let clamped = state.sidebar_scroll.clamp(0., max_scroll);
    if state.sidebar_scroll != clamped {
        state.sidebar_scroll = clamped;
        ui.ctx().request_repaint();
    }
    crate::widgets::scroll_indicator(
        ui,
        egui::Id::new("shortcut-navigation"),
        crate::widgets::scroll_track(clip.with_max_x(width - t::sidebar_layout::GRIP / 2.)),
        &mut state.sidebar_scroll,
        max_scroll,
    );
}
fn paragraph(ui: &Ui, r: Rect, label: &str, size: f32, color: egui::Color32) {
    let mut job = egui::text::LayoutJob::simple(label.into(), t::font(size), color, r.width());
    job.halign = egui::Align::Center;
    for section in &mut job.sections {
        section.format.line_height = Some(size * d::PX_1_45);
    }
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(pos2(r.center().x, r.top()), g, color);
}
pub fn items(settings: &ShortcutSettings, key: Shortcut) -> Vec<MenuItem> {
    if key == Shortcut::Keypad {
        return [
            ("Esc", "KEY_ESC"),
            ("Tab", "KEY_TAB"),
            ("⌫", "KEY_BACKSPACE"),
            ("/", "KEY_KPSLASH"),
            ("7", "KEY_7"),
            ("8", "KEY_8"),
            ("9", "KEY_9"),
            ("*", "KEY_KPASTERISK"),
            ("4", "KEY_4"),
            ("5", "KEY_5"),
            ("6", "KEY_6"),
            ("−", "KEY_KPMINUS"),
            ("1", "KEY_1"),
            ("2", "KEY_2"),
            ("3", "KEY_3"),
            ("+", "KEY_KPPLUS"),
            ("0", "KEY_0"),
            (".", "KEY_DOT"),
            ("Enter", "KEY_ENTER"),
        ]
        .into_iter()
        .map(|(label, key)| MenuItem {
            label: label.into(),
            action: KeyAction::Keystroke {
                label: label.into(),
                keys: vec![key.into()],
            },
        })
        .collect();
    }
    let m = menu(settings, key);
    (0..if key == Shortcut::AppShortcuts { 12 } else { 8 })
        .map(|i| m.items.get(i).cloned().unwrap_or_default())
        .collect()
}
pub fn item_label(l: &Locale, item: &MenuItem) -> String {
    if !item.label.is_empty() {
        return item.label.clone();
    }
    match &item.action {
        KeyAction::Keystroke { keys, label } => {
            if label.is_empty() {
                keys.join("+")
            } else {
                l.t(label)
            }
        }
        KeyAction::Run { .. } => l.t("Open/Run..."),
        KeyAction::Modifier { .. } => l.t("Keyboard modifier..."),
        KeyAction::PrecisionMode => l.t("Precision mode..."),
        KeyAction::ModeToggle => l.t("Mode toggle..."),
        _ => l.t(&devices::action_label(&item.action)),
    }
}
pub fn item_icon(item: &MenuItem) -> String {
    match &item.action {
        KeyAction::Keystroke { keys, .. } => {
            let presets = [
                ("undo", vec!["KEY_LEFTCTRL", "KEY_Z"]),
                ("redo", vec!["KEY_LEFTCTRL", "KEY_LEFTSHIFT", "KEY_Z"]),
                ("select_all", vec!["KEY_LEFTCTRL", "KEY_A"]),
                ("cut", vec!["KEY_LEFTCTRL", "KEY_X"]),
                ("copy", vec!["KEY_LEFTCTRL", "KEY_C"]),
                ("paste", vec!["KEY_LEFTCTRL", "KEY_V"]),
                ("save", vec!["KEY_LEFTCTRL", "KEY_S"]),
            ];
            presets
                .into_iter()
                .find(|(_, preset)| keys == preset)
                .map(|(name, _)| name.to_string())
                .unwrap_or("keyboard".into())
        }
        _ => serde_json::to_value(&item.action)
            .ok()
            .and_then(|v| v["type"].as_str().map(String::from))
            .unwrap_or("disabled".into()),
    }
}
fn step(value: u8) -> usize {
    usize::from(value.clamp(1, 5) - 1)
}
pub fn menu_size(m: &OnScreen, key: Shortcut) -> egui::Vec2 {
    if is_radial(key) {
        return vec2(s::RADIAL_SIZES[step(m.size)], s::RADIAL_SIZES[step(m.size)]);
    }
    let cell = s::CELL_SIZES[step(m.size)];
    vec2(
        cell * 4. + s::CELL_GAP * 3. + s::GRID_PAD * 2.,
        cell * if key == Shortcut::Keypad { 5. } else { 3. }
            + s::CELL_GAP * if key == Shortcut::Keypad { 4. } else { 2. }
            + s::GRID_HEADER
            + s::GRID_BOTTOM,
    )
}
#[derive(Default)]
pub struct MenuResponse {
    pub item: Option<usize>,
    pub close: bool,
}
pub fn draw_menu(
    ui: &mut Ui,
    l: &Locale,
    settings: &ShortcutSettings,
    key: Shortcut,
    origin: egui::Pos2,
    selected: Option<usize>,
    preview: bool,
) -> MenuResponse {
    let m = menu(settings, key);
    let size = menu_size(m, key);
    let r = Rect::from_min_size(origin, size);
    if is_radial(key) {
        return draw_radial(ui, l, key, settings, r, selected, preview);
    }

    let font = s::TEXT_SIZES[step(m.text_size)];
    let entries = items(settings, key);
    let mut response = MenuResponse::default();
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 10],
            blur: 60,
            spread: 0,
            color: s::SHADOW,
        }
        .as_shape(r, t::CARD_RADIUS),
    );
    ui.painter().rect(
        r,
        t::CARD_RADIUS,
        t::panel(ui.ctx()),
        Stroke::new(t::BORDER, t::LINE),
        StrokeKind::Inside,
    );
    text(
        ui,
        origin.x + d::PX_15,
        origin.y + d::PX_16,
        &l.t(title(key)),
        font,
        t::MUTED,
    );
    let close = rect(
        r.right() - d::PX_41,
        origin.y + d::PX_11,
        d::PX_26,
        d::PX_26,
    );
    let close_response = click(ui, close, ("close-menu", key.name()), &l.t("Close"));
    if close_response.hovered() {
        ui.painter()
            .rect_filled(close, t::FULL_RADIUS, t::interaction::WHITE_8);
    }
    icon(
        ui,
        "close",
        Rect::from_center_size(close.center(), vec2(d::PX_14, d::PX_14)),
        crate::widgets::hover_color(&close_response, t::MUTED, t::TEXT),
    );
    response.close = close_response.clicked();
    let cell = s::CELL_SIZES[step(m.size)];
    for (i, item) in entries.iter().enumerate() {
        let (col, row, span) = if key == Shortcut::Keypad && i >= 16 {
            match i {
                16 => (0, 4, 2),
                17 => (2, 4, 1),
                _ => (3, 4, 1),
            }
        } else {
            (i % 4, i / 4, 1)
        };
        let r = rect(
            origin.x + s::GRID_PAD + col as f32 * (cell + s::CELL_GAP),
            origin.y + s::GRID_HEADER + row as f32 * (cell + s::CELL_GAP),
            cell * span as f32 + s::CELL_GAP * (span - 1) as f32,
            cell,
        );
        let hit = click(ui, r, ("menu-item", key.name(), i), &item_label(l, item));
        ui.painter().rect_filled(
            r,
            t::RADIUS,
            if selected == Some(i) {
                t::ACCENT
            } else if hit.hovered() {
                s::HOVER
            } else {
                t::RAISED
            },
        );
        label(ui, l, item, r.center(), r.width() - d::PX_8, font, key);
        if hit.clicked() {
            response.item = Some(i);
        }
    }
    response
}
pub(crate) fn is_radial(key: Shortcut) -> bool {
    matches!(key, Shortcut::ExpressMenu | Shortcut::RadialMenu)
}

fn radial_font(scale: f32, text_size: f32) -> egui::FontId {
    t::font(ring::LABEL_FONT * scale * text_size / ring::LABEL_DEFAULT_TEXT_SIZE)
}

/// Extra space above and below the ring for a label at either pole.
pub(crate) fn radial_label_margin(ui: &Ui, menu: &OnScreen, diameter: f32) -> f32 {
    let scale = diameter / ring::DIAMETER;
    let font = radial_font(scale, s::TEXT_SIZES[step(menu.text_size)]);
    let text_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let extent = ring::ORBIT
        + ring::ACTIVE_RADIUS
        + ring::RING_GAP
        + ring::RING_WIDTH
        + ring::LABEL_GAP
        + ring::LABEL_ARROW_HEIGHT
        + 2. * ring::LABEL_PADDING.y;
    (extent * scale + text_height - diameter / 2.).max(0.)
}

fn radial_angle(index: usize, count: usize) -> f32 {
    index as f32 / count as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2
}

fn radial_item(delta: egui::Vec2, diameter: f32, count: usize) -> Option<usize> {
    let radius = delta.length() / diameter;
    if !(ring::HIT_INNER_RATIO..=ring::HIT_OUTER_RATIO).contains(&radius) {
        return None;
    }
    let turn = (delta.angle() + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU)
        / std::f32::consts::TAU;
    Some((turn * count as f32).round() as usize % count)
}

fn draw_radial(
    ui: &mut Ui,
    locale: &Locale,
    key: Shortcut,
    settings: &ShortcutSettings,
    bounds: Rect,
    selected: Option<usize>,
    preview: bool,
) -> MenuResponse {
    let center = bounds.center();
    let diameter = bounds.width();
    let scale = diameter / ring::DIAMETER;
    let entries = items(settings, key);
    let count = entries.len();
    let hit = ui.interact(
        bounds,
        ui.id().with(("menu", key.name())),
        egui::Sense::click(),
    );
    hit.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, locale.t(title(key)))
    });
    let pointer = crate::widgets::pointer(ui)
        .filter(|p| ui.clip_rect().contains(*p) && crate::widgets::contains_pointer(ui, bounds));
    let hovered = pointer.and_then(|p| radial_item(p - center, diameter, count));
    let enabled = |i: usize| {
        entries
            .get(i)
            .is_some_and(|item| item.action != KeyAction::Disabled)
    };
    let active = if preview {
        selected.filter(|&i| i < count)
    } else {
        hovered.filter(|&i| enabled(i))
    };
    let close_radius = ring::HUB_RADIUS * scale;
    if hovered.is_some_and(|i| preview || enabled(i))
        || pointer.is_some_and(|p| p.distance(center) < close_radius)
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let clicked = hit.clicked().then(|| crate::widgets::press(ui)).flatten();
    let response = MenuResponse {
        close: clicked.is_some_and(|p| p.distance(center) < close_radius),
        item: clicked
            .and_then(|p| radial_item(p - center, diameter, count))
            .filter(|&i| preview || enabled(i)),
    };

    let hover_progress = |i, is_active| {
        ui.ctx().animate_bool_with_time_and_easing(
            hit.id.with(i),
            is_active,
            ring::HOVER_TIME,
            egui::emath::easing::quadratic_out,
        )
    };
    let active_progress = active.map_or(0., |i| hover_progress(i, true));
    if let Some(i) = active {
        let angle = radial_angle(i, count);
        let toward = vec2(angle.cos(), angle.sin());
        let across = vec2(-toward.y, toward.x);
        let radius = egui::lerp(ring::BUTTON_RADIUS..=ring::ACTIVE_RADIUS, active_progress);
        let inner = ring::BEAM_HUB_WIDTH / 2.;
        let outer = radius * ring::BEAM_BUTTON_WIDTH_RATIO;
        // End on the button chord of the requested width.
        let end = ring::ORBIT - (radius * radius - outer * outer).sqrt();
        let mut beam = egui::Mesh::default();
        for (index, (distance, half_width, color)) in [
            (0., inner, ring::BEAM_AT_HUB),
            (ring::HUB_RADIUS, inner, ring::BEAM_AT_HUB),
            (end, outer, ring::BEAM_AT_BUTTON),
        ]
        .into_iter()
        .enumerate()
        {
            let at = center + toward * (distance * scale);
            let half_width = half_width * scale;
            beam.colored_vertex(at - across * half_width, color);
            beam.colored_vertex(at + across * half_width, color);
            if index > 0 {
                let a = (index * 2) as u32;
                beam.add_triangle(a - 2, a - 1, a);
                beam.add_triangle(a - 1, a + 1, a);
            }
        }
        ui.painter().add(egui::Shape::mesh(beam));
    }

    // Paint the active button last so its halo and outline sit above its neighbours.
    for i in (0..count).filter(|&i| Some(i) != active).chain(active) {
        let item = &entries[i];
        let angle = radial_angle(i, count);
        let at = center + vec2(angle.cos(), angle.sin()) * (ring::ORBIT * scale);
        let is_active = active == Some(i);
        let progress = if is_active {
            active_progress
        } else {
            hover_progress(i, false)
        };
        let radius = egui::lerp(ring::BUTTON_RADIUS..=ring::ACTIVE_RADIUS, progress) * scale;
        paint_radial_button(ui.painter(), at, radius, scale, is_active);
        let icon_size = if is_active {
            ring::ACTIVE_ICON
        } else {
            ring::ICON
        };
        icon(
            ui,
            &item_icon(item),
            Rect::from_center_size(at, egui::Vec2::splat(icon_size * scale)),
            if enabled(i) {
                t::TEXT
            } else {
                ring::DISABLED_ICON
            },
        );
        if is_active {
            let text_size = s::TEXT_SIZES[step(menu(settings, key).text_size)];
            let above = i < count / 4 || i > 3 * count / 4;
            radial_label(
                ui,
                bounds,
                at,
                radius,
                above,
                radial_font(scale, text_size),
                item_label(locale, item),
            );
        }
    }
    ui.painter()
        .circle_filled(center, ring::HUB_RADIUS * scale, ring::HUB);
    icon(
        ui,
        "close",
        Rect::from_center_size(center, egui::Vec2::splat(ring::HUB_ICON * scale)),
        ring::HUB_ICON_COLOR,
    );
    response
}

pub(crate) fn paint_radial_button(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    scale: f32,
    active: bool,
) {
    let button_rect = Rect::from_center_size(center, egui::Vec2::splat(2. * radius));
    painter.add(
        egui::epaint::Shadow {
            offset: [0, (ring::SHADOW_OFFSET * scale).round() as i8],
            blur: (ring::SHADOW_BLUR * scale).round() as u8,
            spread: 0,
            color: ring::SHADOW,
        }
        .as_shape(button_rect, radius.round() as u8),
    );
    if active {
        let rim = radius + (ring::RING_GAP + ring::RING_WIDTH) * scale;
        paint_radial_halo(painter, center, rim, ring::HALO_BLUR * scale);
        painter.circle_stroke(
            center,
            rim - ring::RING_WIDTH * scale / 2.,
            Stroke::new(ring::RING_WIDTH * scale, t::TEXT),
        );
    }
    painter.circle_filled(
        center,
        radius,
        if active { t::ACCENT } else { ring::BUTTON },
    );
    if !active {
        painter.circle_stroke(
            center,
            radius - ring::BUTTON_BORDER_WIDTH * scale / 2.,
            Stroke::new(ring::BUTTON_BORDER_WIDTH * scale, ring::BUTTON_BORDER),
        );
    }
}

fn paint_radial_halo(painter: &egui::Painter, center: egui::Pos2, radius: f32, blur: f32) {
    let mut halo = egui::Mesh::default();
    for i in 0..=ring::GRADIENT_SEGMENTS {
        let angle = i as f32 / ring::GRADIENT_SEGMENTS as f32 * std::f32::consts::TAU;
        let dir = vec2(angle.cos(), angle.sin());
        halo.colored_vertex(center + dir * radius, ring::HALO);
        halo.colored_vertex(center + dir * (radius + blur), t::CLEAR);
        if i > 0 {
            let index = i * 2;
            halo.add_triangle(index - 2, index - 1, index);
            halo.add_triangle(index - 1, index + 1, index);
        }
    }
    painter.add(egui::Shape::mesh(halo));
}

fn radial_label(
    ui: &Ui,
    bounds: Rect,
    center: egui::Pos2,
    radius: f32,
    above: bool,
    font: egui::FontId,
    label: String,
) {
    let scale = bounds.width() / ring::DIAMETER;
    let pad = ring::LABEL_PADDING * scale;
    let mut job =
        egui::text::LayoutJob::simple(label, font, ring::LABEL_TEXT, bounds.width() - 2. * pad.x);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.break_on_newline = false;
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let size = galley.size() + 2. * pad;
    let left =
        (center.x - size.x / 2.).clamp(bounds.left(), (bounds.right() - size.x).max(bounds.left()));
    let sign = if above { -1. } else { 1. };
    let tip =
        center.y + sign * (radius + (ring::RING_GAP + ring::RING_WIDTH + ring::LABEL_GAP) * scale);
    let edge = tip + sign * ring::LABEL_ARROW_HEIGHT * scale;
    let top = if above { edge - size.y } else { edge };
    let bubble = Rect::from_min_size(pos2(left, top), size);
    let half_arrow = ring::LABEL_ARROW_WIDTH * scale / 2.;
    let arrow_x = center
        .x
        .clamp(bubble.left() + pad.x, bubble.right() - pad.x);
    let radius = ring::LABEL_RADIUS * scale;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, (ring::LABEL_SHADOW_OFFSET * scale).round() as i8],
            blur: (ring::LABEL_SHADOW_BLUR * scale).round() as u8,
            spread: 0,
            color: ring::LABEL_SHADOW,
        }
        .as_shape(bubble, radius.round() as u8),
    );
    // Overlap the fill so antialiasing cannot leave a seam at the join.
    let join = edge + sign * ring::LABEL_ARROW_OVERLAP * scale;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            pos2(arrow_x, tip),
            pos2(arrow_x - half_arrow, edge),
            pos2(arrow_x - half_arrow, join),
            pos2(arrow_x + half_arrow, join),
            pos2(arrow_x + half_arrow, edge),
        ],
        ring::LABEL_FILL,
        Stroke::NONE,
    ));
    ui.painter().rect_filled(bubble, radius, ring::LABEL_FILL);
    ui.painter()
        .galley(bubble.min + pad, galley, ring::LABEL_TEXT);
}

fn label(
    ui: &Ui,
    l: &Locale,
    item: &MenuItem,
    c: egui::Pos2,
    width: f32,
    font: f32,
    key: Shortcut,
) {
    let keypad = key == Shortcut::Keypad;
    let color = if item.action == KeyAction::Disabled {
        t::FAINT
    } else {
        t::TEXT
    };
    let label = item_label(l, item);
    if keypad {
        if label == "⌫" {
            let w = font * d::PX_0_9;
            let h = font / 2.;
            ui.painter().add(egui::Shape::closed_line(
                vec![
                    c + vec2(-w, 0.),
                    c + vec2(-w + d::PX_6, -h),
                    c + vec2(w, -h),
                    c + vec2(w, h),
                    c + vec2(-w + d::PX_6, h),
                ],
                Stroke::new(t::BORDER, color),
            ));
            for sign in [-1., 1.] {
                ui.painter().line_segment(
                    [c + vec2(-h, sign * h), c + vec2(h, -sign * h)],
                    Stroke::new(t::BORDER, color),
                );
            }
        } else {
            ui.painter().text(
                c - vec2(0., d::PX_1),
                Align2::CENTER_CENTER,
                label,
                t::font(font * d::PX_1_5),
                color,
            );
        }
        return;
    }
    let mut job = egui::text::LayoutJob::simple(label, t::font(font), color, width);
    job.halign = egui::Align::Center;
    for section in &mut job.sections {
        section.format.line_height = Some(font * d::PX_1_15);
    }
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let icon_size = font * d::PX_1_9;
    let top = c.y - (icon_size + d::PX_4 + galley.size().y) / 2.;
    icon(
        ui,
        &item_icon(item),
        rect(c.x - icon_size / 2., top + d::PX_1, icon_size, icon_size),
        color,
    );
    ui.painter().galley(
        pos2(c.x, top + icon_size + d::PX_4 - d::PX_1),
        galley,
        color,
    );
}
pub fn show(ui: &mut Ui, l: &Locale, c: &mut Config, state: &mut State) {
    if state.page == 0 {
        start(ui, l, state);
        return;
    }
    let bounds = crate::widgets::view(ui);
    // Entry actions open in the right panel, as on the pen and ExpressKeys
    // pages; the preview and its options move over to make room.
    state.actions.panel_right = true;
    state.actions.panel_keys = false;
    let slide = super::pen::panel_progress(ui.ctx(), state.actions.selected.is_some());
    let left = t::SIDEBAR + d::PX_1;
    let full = bounds.right() - d::PX_1 - left;
    let width = full - slide * (p::PANEL_WIDTH + p::CONTENT_RIGHT);
    let clip = rect(left, t::HEADER, full, bounds.bottom() - t::HEADER - d::PX_1);
    let mut content = ui.new_child(egui::UiBuilder::new().max_rect(clip));
    content.set_clip_rect(clip);
    let background = click(&mut content, clip, "dismiss-menu-actions", "");
    let ui_content = &mut content;
    if let Some(key) = key(state.page) {
        let m = menu(&c.shortcuts, key);
        let size = menu_size(m, key);
        let label_margin = if is_radial(key) {
            radial_label_margin(ui_content, m, size.x)
        } else {
            0.
        };
        let editing = state.actions.selected.is_some() && key != Shortcut::Keypad;
        let available = (width - 2. * s::CARD_GAP).min(s::MAX_WIDTH);
        let min_preview = s::PREVIEW_WIDTH;
        let split = available >= min_preview + s::CARD_GAP + s::MENU_MIN;
        let preview_width = if split {
            min_preview.max(available / 2.)
        } else {
            available
        };
        let x = left + (width - available) / 2.;
        let preview_height = size.y + 2. * label_margin + s::MENU_HINT + 2. * s::INSET;
        let options_height = s::MENU_OPTIONS + if editing { s::MENU_EDITOR } else { 0. };
        let content_height = s::TITLE_HEIGHT
            + s::CARD_GAP
            + if split {
                preview_height.max(options_height + s::RESET_HEIGHT)
            } else {
                preview_height + s::CARD_GAP + options_height + s::RESET_HEIGHT
            };
        let max_scroll = (content_height - clip.height()).max(0.);
        state.scroll = state.scroll.min(max_scroll);
        if crate::widgets::contains_pointer(ui_content, clip) {
            state.scroll =
                (state.scroll - crate::widgets::page_wheel(ui_content)).clamp(0., max_scroll);
        }
        crate::widgets::scroll_indicator(
            ui_content,
            egui::Id::new("shortcuts-scroll"),
            crate::widgets::scroll_track(rect(left, clip.top(), width, clip.height())),
            &mut state.scroll,
            max_scroll,
        );
        let dy = state.scroll;
        ui_content.painter().text(
            pos2(x, clip.top() + s::INSET - dy),
            Align2::LEFT_TOP,
            l.t(title(key)),
            t::semibold(d::PX_26),
            t::TEXT,
        );
        let top = clip.top() + s::TITLE_HEIGHT - dy;
        card(ui_content, rect(x, top, preview_width, preview_height));
        let menu_origin = pos2(
            x + (preview_width - size.x) / 2.,
            top + s::INSET + label_margin,
        );
        let radial = is_radial(key);
        let response = draw_menu(
            ui_content,
            l,
            &c.shortcuts,
            key,
            menu_origin,
            state.actions.selected,
            true,
        );
        let hint_y = menu_origin.y
            + size.y
            + if radial {
                d::PX_26.max(label_margin + d::PX_8)
            } else {
                d::PX_23
            };
        let hint = if key == Shortcut::Keypad {
            "Each key types once and closes the keypad."
        } else {
            "Click an entry to choose its action. Assign this menu to a pen button or ExpressKey to open it."
        };
        paragraph(
            ui_content,
            rect(
                x + s::INSET,
                hint_y,
                preview_width - 2. * s::INSET,
                d::PX_90,
            ),
            &l.t(hint),
            d::PX_15,
            t::MUTED,
        );
        let options = if split {
            rect(
                x + preview_width + s::CARD_GAP,
                top,
                available - preview_width - s::CARD_GAP,
                options_height,
            )
        } else {
            rect(
                x,
                top + preview_height + s::CARD_GAP,
                available,
                options_height,
            )
        };
        card(ui_content, options);
        let ox = options.left() + s::INSET;
        let oy = options.top() + s::INSET;
        let row = |delta| rect(ox, oy + delta, options.width() - 2. * s::INSET, d::PX_92);
        let m = menu_mut(&mut c.shortcuts, key);
        slider_row(
            ui_content,
            l,
            row(0.),
            "Size",
            &mut m.size,
            ("Small", "Large"),
            "Adjusts the size of the panel and its buttons.",
        );
        slider_row(
            ui_content,
            l,
            row(s::SLIDER_STEP_PAN),
            "Text size",
            &mut m.text_size,
            ("Small", "Large"),
            "Changes the size of the shortcut labels.",
        );
        toggle(
            ui_content,
            l,
            row(s::MENU_TOGGLE),
            "Display at cursor",
            &mut m.at_cursor,
            "Opens the panel next to the pointer.",
        );
        // The selected entry's name comes last, so nothing above it moves.
        if let Some(index) = state.actions.selected.filter(|_| editing) {
            if m.items.len() <= index {
                m.items.resize(index + 1, Default::default());
            }
            let ny = oy + s::MENU_NAME;
            text(ui_content, ox, ny, &l.t("Label"), d::PX_16, t::TEXT);
            let field = rect(ox, ny + d::PX_28, row(0.).width(), d::PX_36);
            ui_content.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                let response = crate::widgets::text_field(
                    ui,
                    field,
                    &mut m.items[index].label,
                    "",
                    usize::MAX,
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, l.t("Label"))
                });
            });
        }
        let default = rect(
            options.right() - d::PX_176,
            options.bottom() + s::CARD_GAP,
            d::PX_176,
            d::PX_34,
        );
        if devices::button(ui_content, default, &l.t("Default")) {
            *menu_mut(&mut c.shortcuts, key) = menu(&ShortcutSettings::default(), key).clone();
            state.actions.selected = None;
        }
        state.actions.menu = Some(key);
        if background.clicked() && !state.actions.capture && state.actions.action_dialog.is_none() {
            state.actions.selected = None;
        }
        devices::overlays(ui, l, c, &Default::default(), &mut state.actions);
        if let Some(index) = response.item.filter(|_| key != Shortcut::Keypad) {
            state.actions.selected = if state.actions.selected == Some(index) {
                None
            } else {
                Some(index)
            };
        }
    } else {
        let max_scroll = gesture(ui_content, l, c, state, clip);
        if crate::widgets::contains_pointer(ui_content, clip) {
            state.scroll =
                (state.scroll - crate::widgets::page_wheel(ui_content)).clamp(0., max_scroll);
        }
        crate::widgets::scroll_indicator(
            ui_content,
            egui::Id::new("gestures-scroll"),
            crate::widgets::scroll_track(clip),
            &mut state.scroll,
            max_scroll,
        );
    }
}
fn start(ui: &mut Ui, l: &Locale, state: &mut State) {
    let bounds = crate::widgets::view(ui);
    let clip = rect(
        d::PX_201,
        t::HEADER,
        bounds.width() - d::PX_202,
        bounds.bottom() - t::HEADER - d::PX_1,
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(clip));
    child.set_clip_rect(clip);
    let ui = &mut child;
    let width = (clip.width() - 2. * s::CARD_GAP).min(s::MAX_WIDTH);
    let left = clip.center().x - width / 2.;
    ui.painter().text(
        pos2(left, clip.top() + s::INSET),
        Align2::LEFT_TOP,
        l.t("On-screen shortcuts"),
        t::semibold(d::PX_26),
        t::TEXT,
    );
    let hint = rect(left, clip.top() + d::PX_60, width, d::PX_40);
    crate::widgets::fit_text(
        ui,
        hint.min,
        &l.t("Assign an on-screen shortcut to a pen button or ExpressKey."),
        d::PX_15,
        width,
        hint,
        t::MUTED,
    );
    let card_width = (width - 2. * s::CARD_GAP) / 3.;
    for (i, (page, name, title, description)) in [
        (
            1,
            "express_menu",
            "Radial menus",
            "Radial menus open around the pen, so reaching an action takes a short flick.",
        ),
        (
            3,
            "app_shortcuts",
            "Grid panels",
            "Grid panels hold more actions, like your app's shortcuts or a numeric keypad.",
        ),
        (
            5,
            "gesture",
            "Pen gestures",
            "Pen gestures scroll, pan and zoom while you hold the button and move the pen.",
        ),
    ]
    .iter()
    .enumerate()
    {
        let x = left + i as f32 * (card_width + s::CARD_GAP);
        let r = rect(x, t::HEADER + d::PX_110, card_width, d::PX_270);
        let response = click(ui, r, ("start-card", i), &l.t(title));
        ui.painter().rect(
            r,
            t::CARD_RADIUS,
            crate::widgets::hover_color(&response, t::panel(ui.ctx()), t::RAISED),
            Stroke::new(t::BORDER, t::LINE),
            StrokeKind::Inside,
        );
        icon(
            ui,
            name,
            rect(x + s::INSET, r.top() + s::INSET, d::PX_44, d::PX_44),
            t::ACCENT,
        );
        ui.painter().text(
            pos2(x + s::INSET, r.top() + d::PX_80),
            Align2::LEFT_TOP,
            l.t(title),
            t::bold(d::PX_15),
            t::TEXT,
        );
        let mut job = egui::text::LayoutJob::simple(
            l.t(description),
            t::font(d::PX_14),
            t::MUTED,
            card_width - 2. * s::INSET,
        );
        for section in &mut job.sections {
            section.format.line_height = Some(d::PX_19_6);
        }
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter()
            .galley(pos2(x + s::INSET, r.top() + d::PX_110), galley, t::MUTED);
        if response.clicked() {
            state.page = *page;
            state.scroll = 0.;
        }
    }
}

fn gesture(ui: &mut Ui, l: &Locale, c: &mut Config, state: &mut State, clip: Rect) -> f32 {
    let page = state.page;
    let width = (clip.width() - 2. * s::CARD_GAP).min(s::MAX_WIDTH);
    let left = clip.center().x - width / 2.;
    let split = clip.width() >= s::SPLIT_MIN;
    let preview = if split {
        (width * s::PREVIEW_SHARE).min(s::PREVIEW_MAX)
    } else {
        width
    };
    let top = clip.top() + s::TITLE_HEIGHT;
    let intro = if split {
        0.
    } else {
        s::COMPACT_HEIGHT + s::CARD_GAP
    };
    let height = if page == 5 {
        2. * s::SPEED_HEIGHT + s::PRECISION_HEIGHT + 2. * s::CARD_GAP + s::RESET_HEIGHT
    } else {
        s::SIMPLE_HEIGHT
    };
    let max_scroll = (top + intro + height + s::CARD_GAP - clip.bottom()).max(0.);
    state.scroll = state.scroll.min(max_scroll);
    ui.painter().text(
        pos2(left, clip.top() + s::INSET),
        Align2::LEFT_TOP,
        l.t(PAGES[page].1),
        t::semibold(d::PX_26),
        t::TEXT,
    );
    let mut body = ui.new_child(egui::UiBuilder::new());
    body.set_clip_rect(clip.with_min_y(top));
    let ui = &mut body;
    let y = top - state.scroll;
    let art = if split { s::ART_SIZE } else { s::COMPACT_ART };
    let panel = rect(
        left,
        if split { top } else { y },
        preview,
        if split {
            s::INTRO_HEIGHT
        } else {
            s::COMPACT_HEIGHT
        },
    );
    card(ui, panel);
    let source = if page == 8 || page == 10 {
        egui::include_image!("../../../../assets/icons/gesture-illustration-vertical.svg")
    } else {
        egui::include_image!("../../../../assets/icons/gesture-illustration.svg")
    };
    let picture = rect(
        panel.center().x - art / 2.,
        panel.top() + d::PX_12,
        art,
        art,
    );
    if page == 5 {
        state.preview.show(ui, l, picture, &c.pan_scroll, source);
    } else {
        egui::Image::new(source).paint_at(ui, picture);
    }
    let hint=match page {
        5=>"Hold the button, touch the tablet and drag: the content moves with the pen.",
        6=>"Hold the button and touch the tablet: the farther you move the pen, the faster it scrolls, even when the pen rests.",
        7=>"Hold the button and drag the tip to pan. Hold it with the pen in the air and move up to zoom in or down to zoom out.",
        8=>"Hold the button, touch the tablet and drag up or down to scroll.",
        9=>"Works like a mouse wheel: the farther you move the pen, the faster it turns.",
        _=>"Hold the button, touch the tablet and move the pen up to zoom in or down to zoom out.",
    };

    paragraph(
        ui,
        rect(
            panel.left() + s::INSET,
            picture.bottom() + d::PX_8,
            preview - 2. * s::INSET,
            d::PX_90,
        ),
        &l.t(hint),
        d::PX_15,
        t::MUTED,
    );
    let offset = if split { preview + s::CARD_GAP } else { 0. };
    let first = rect(
        left + offset,
        y + intro,
        width - offset,
        if page == 5 {
            s::SPEED_HEIGHT
        } else {
            s::SIMPLE_HEIGHT
        },
    );
    if page == 5 {
        pan_options(ui, l, &mut c.pan_scroll, first);
    } else {
        card(ui, first);
        let speed = match page {
            6 => &mut c.gestures.legacy_speed,
            7 => &mut c.gestures.pan_zoom_speed,
            8 => &mut c.gestures.scroll_speed,
            9 => &mut c.gestures.wheel_speed,
            _ => &mut c.gestures.zoom_speed,
        };

        let row = control(first, 0.).translate(vec2(0., -d::PX_20));
        slider_row(ui, l, row, "Speed", speed, ("Slow", "Fast"), "");
    }
    max_scroll
}

pub(super) fn card(ui: &Ui, r: Rect) {
    ui.painter().rect(
        r,
        s::CARD_RADIUS,
        t::panel(ui.ctx()),
        Stroke::new(t::BORDER, t::LINE),
        StrokeKind::Inside,
    );
}

fn control(card: Rect, offset: f32) -> Rect {
    rect(
        card.left() + s::INSET,
        card.top() + s::ROW_TOP + offset,
        card.width() - 2. * s::INSET,
        d::PX_92,
    )
}

fn group(ui: &mut Ui, l: &Locale, r: Rect, title: &str) -> bool {
    card(ui, r);
    let center = pos2(r.right() - s::INSET - d::PX_10, r.top() + d::PX_28);
    ui.painter().text(
        pos2(r.left() + s::INSET, center.y),
        Align2::LEFT_CENTER,
        l.t(title),
        t::semibold(d::PX_17),
        t::TEXT,
    );
    let description = format!("{} · {}", l.t("Default"), l.t(title));
    let reset = click(
        ui,
        Rect::from_center_size(center, vec2(d::PX_30, d::PX_30)),
        ("reset-group", title),
        &description,
    )
    .on_hover_text(description);
    let color = crate::widgets::hover_color(&reset, t::MUTED, t::ACCENT);
    let points = (0..=24)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / 28. - std::f32::consts::FRAC_PI_2;
            center + vec2(a.cos(), a.sin()) * d::PX_7
        })
        .collect();
    ui.painter().add(egui::Shape::line(
        points,
        Stroke::new(t::BORDER * 1.5, color),
    ));
    ui.painter().add(egui::Shape::line(
        vec![
            center + vec2(d::PX_3, -d::PX_10),
            center + vec2(-d::PX_1, -d::PX_7),
            center + vec2(d::PX_3, -d::PX_4),
        ],
        Stroke::new(t::BORDER * 1.5, color),
    ));
    reset.clicked()
}

fn row_help(ui: &mut Ui, l: &Locale, row: Rect, title: &str, tip: &str) {
    let hovered = ui.rect_contains_pointer(row) && !ui.input(|i| i.pointer.any_down());
    crate::widgets::help_tooltip(
        ui,
        l,
        pos2(row.right() - d::PX_10, row.top() + d::PX_10),
        title,
        tip,
        hovered,
    );
}

fn slider_row(
    ui: &mut Ui,
    l: &Locale,
    row: Rect,
    title: &str,
    value: &mut u8,
    ends: (&str, &str),
    tip: &str,
) {
    let min = if title == "Scroll stabilization" {
        0
    } else {
        1
    };
    crate::widgets::slider(ui, l, row, title, "", value, min..=5, ends);
    let gap = if tip.is_empty() { 0. } else { d::PX_36 };
    ui.painter().text(
        pos2(row.right() - gap, row.top() + d::PX_10),
        Align2::RIGHT_CENTER,
        format!("{}/5", *value),
        t::semibold(d::PX_14),
        t::MUTED,
    );
    if !tip.is_empty() {
        row_help(ui, l, row.with_max_y(row.top() + d::PX_24), title, tip);
    }
}

fn toggle(ui: &mut Ui, l: &Locale, row: Rect, title: &str, value: &mut bool, tip: &str) {
    let row = row.with_max_y(row.top() + d::PX_30);
    let target = if tip.is_empty() {
        row
    } else {
        row.with_max_x(row.right() - d::PX_32)
    };
    let label = l.t(title);
    let response = click(ui, target, title, &label);
    if response.clicked() {
        *value = !*value;
    }
    let color = crate::widgets::hover_color(&response, t::TEXT, t::ACCENT);
    crate::widgets::fit_text(
        ui,
        row.min + vec2(0., d::PX_5),
        &label,
        d::PX_15,
        target.width() - d::PX_64,
        target,
        color,
    );
    devices::draw_switch(ui, target.right() - d::PX_52, row.top(), *value, title);
    if !tip.is_empty() {
        row_help(ui, l, row.translate(vec2(0., d::PX_5)), title, tip);
    }
}

fn pan_options(ui: &mut Ui, l: &Locale, pan: &mut tablet_config::PanScrollSettings, first: Rect) {
    let defaults = tablet_config::PanScrollSettings::default();
    let second = rect(
        first.left(),
        first.bottom() + s::CARD_GAP,
        first.width(),
        s::PRECISION_HEIGHT,
    );
    let third = rect(
        first.left(),
        second.bottom() + s::CARD_GAP,
        first.width(),
        s::SPEED_HEIGHT,
    );
    if group(ui, l, first, "Speed and acceleration") {
        pan.speed = defaults.speed;
        pan.adaptive_acceleration = defaults.adaptive_acceleration;
    }
    slider_row(
        ui,
        l,
        control(first, 0.),
        "Speed",
        &mut pan.speed,
        ("Slow", "Fast"),
        "How far the content moves for the same pen stroke.",
    );
    toggle(
        ui,
        l,
        control(first, s::SLIDER_STEP_PAN),
        "Adaptive acceleration",
        &mut pan.adaptive_acceleration,
        "Fast strokes scroll farther. Slow strokes stay precise.",
    );
    if group(ui, l, second, "Direction and precision") {
        pan.content_follows_pen = defaults.content_follows_pen;
        pan.axis_lock = defaults.axis_lock;
        pan.stabilization = defaults.stabilization;
    }
    toggle(
        ui,
        l,
        control(second, 0.),
        "Content follows the pen",
        &mut pan.content_follows_pen,
        "Move content with the pen. Turn off to reverse the direction.",
    );
    toggle(
        ui,
        l,
        control(second, s::ROW_STEP),
        "Smart axis lock",
        &mut pan.axis_lock,
        "Ignore small sideways deviations during horizontal or vertical strokes.",
    );
    slider_row(
        ui,
        l,
        control(second, 2. * s::ROW_STEP),
        "Scroll stabilization",
        &mut pan.stabilization,
        ("Off", "Strong"),
        "Higher levels smooth out more pen jitter.",
    );
    if group(ui, l, third, "After release") {
        pan.inertia = defaults.inertia;
        pan.inertia_duration = defaults.inertia_duration;
    }
    toggle(
        ui,
        l,
        control(third, 0.),
        "Inertial scrolling",
        &mut pan.inertia,
        "After a quick stroke, scrolling slows to a stop when you release.",
    );
    ui.add_enabled_ui(pan.inertia, |ui| {
        slider_row(
            ui,
            l,
            control(third, s::ROW_STEP),
            "Inertia duration",
            &mut pan.inertia_duration,
            ("Short", "Long"),
            "Controls how long scrolling continues after release. Requires inertia.",
        )
    });
    if devices::button(
        ui,
        rect(
            third.right() - d::PX_176,
            third.bottom() + s::CARD_GAP,
            d::PX_176,
            d::PX_34,
        ),
        &l.t("Default"),
    ) {
        *pan = defaults;
    }
}

/// Local drag surface. Screen points approximate physical pen travel.
#[derive(Default)]
struct Preview {
    motion: pan::Motion,
    offset: egui::Vec2,
}
impl Preview {
    fn show(
        &mut self,
        ui: &mut Ui,
        l: &Locale,
        r: Rect,
        cfg: &tablet_config::PanScrollSettings,
        source: egui::ImageSource<'_>,
    ) {
        let response = ui
            .interact(r, ui.id().with("pan-preview"), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(l.t("Test area"));
        let now = std::time::SystemTime::now();
        if response.drag_started() {
            self.motion.start(now, cfg);
        }
        if response.drag_stopped() {
            self.motion.lift(now, cfg);
        }
        let delta = if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let v = response.drag_delta() / s::POINTS_PER_MM;
            self.motion.drag(now, (v.x.into(), v.y.into()), cfg)
        } else if self.motion.gliding() && cfg.inertia {
            ui.ctx().request_repaint();
            self.motion
                .advance(ui.input(|i| i.stable_dt.into()))
                .unwrap_or_default()
        } else {
            self.motion.cancel();
            (0., 0.)
        };
        let gain = (cfg.v120_per_mm() / tablet_config::v120_per_mm(3)) as f32 * s::POINTS_PER_MM;
        self.offset += vec2(delta.0 as f32, delta.1 as f32)
            * if cfg.content_follows_pen { gain } else { -gain };
        if response.dragged() || self.motion.gliding() || response.hovered() {
            let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            let step = s::GRID_STEP;
            let origin = r.min
                + vec2(
                    self.offset.x.rem_euclid(step),
                    self.offset.y.rem_euclid(step),
                );
            let n = (r.width() / step).ceil() as usize;
            for i in 0..n {
                for j in 0..n {
                    painter.circle_filled(
                        origin + vec2(i as f32, j as f32) * step,
                        d::PX_2,
                        t::ACCENT.gamma_multiply(0.55),
                    );
                }
            }
        }
        if !response.dragged() && !self.motion.gliding() {
            let mut picture = r;
            if response.hovered() {
                let phase = ui.input(|i| i.time as f32) * std::f32::consts::TAU / s::DEMO_PERIOD;
                picture = picture
                    .shrink(d::PX_8)
                    .translate(vec2(phase.sin(), phase.cos()) * d::PX_8);
                ui.ctx().request_repaint();
            }
            egui::Image::new(source).paint_at(ui, picture);
        }
    }
}
