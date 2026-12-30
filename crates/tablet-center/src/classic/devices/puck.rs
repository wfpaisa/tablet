//! Mouse page: the Intuos4 / Pro 2013 puck's buttons, tracking and screen.
use super::*;
use crate::theme::puck_layout as pk;
use tablet_config::{PuckMode, PuckScreen, PUCK_BUTTON_COUNT, PUCK_BUTTON_NAMES};

pub const ABSOLUTE_HINT: &str = "Each spot on the tablet is a spot on the screen, like the pen.";
pub const RELATIVE_HINT: &str =
    "Moves the pointer like a regular mouse. Lift the mouse off the tablet to reposition it.";

pub(super) fn puck(ui: &mut Ui, l: &Locale, c: &mut Config, status: &Response, s: &mut State) {
    use crate::classic::shortcuts::card;
    use t::shortcuts_layout as layout;
    let w = crate::widgets::view(ui).right();
    let h = crate::widgets::view(ui).bottom();
    ui.painter().text(
        pos2(d::PX_201 + layout::CARD_GAP, t::HEADER + layout::INSET),
        Align2::LEFT_TOP,
        l.t("Mouse"),
        t::semibold(d::PX_26),
        t::TEXT,
    );
    // The column gives way to the actions panel sliding in on the right.
    let slide = crate::classic::pen::panel_progress(ui.ctx(), s.selected.is_some());
    let left = d::PX_201 + layout::CARD_GAP;
    let right = (w - p::CONTENT_RIGHT - slide * (p::PANEL_WIDTH + pk::PANEL_GAP))
        .min(left + pk::COLUMN_MAX);
    let width = right - left;
    let x = left + layout::INSET;
    let inner = width - 2. * layout::INSET;
    let top = t::HEADER + layout::TITLE_HEIGHT;

    let displays = &status.displays;
    let relative = c.puck.mode == PuckMode::Relative;
    let buttons_height =
        layout::ROW_TOP + PUCK_BUTTON_COUNT as f32 * pk::BUTTON_ROW + pk::CARD_BOTTOM;
    let tracking_height = layout::ROW_TOP
        + 2. * pk::RADIO_STEP
        + pk::HINT_HEIGHT
        + if relative { 2. * pk::SLIDER_HEIGHT } else { 0. }
        + pk::CARD_BOTTOM;
    let screen_height =
        layout::ROW_TOP + (2 + displays.len()) as f32 * pk::RADIO_STEP + pk::CARD_BOTTOM;
    let second = buttons_height + layout::CARD_GAP;
    let third = second + tracking_height + layout::CARD_GAP;
    let reset = third + screen_height + layout::CARD_GAP;

    let viewport = rect(left, top, w - left, h - top);
    let max_scroll = (reset + layout::RESET_HEIGHT - viewport.height()).max(0.);
    if crate::widgets::contains_pointer(ui, viewport) {
        s.puck_scroll -= crate::widgets::page_wheel(ui);
    }
    s.puck_scroll = s.puck_scroll.clamp(0., max_scroll);
    crate::widgets::scroll_indicator(
        ui,
        egui::Id::new("puck-scroll"),
        crate::widgets::scroll_track(viewport),
        &mut s.puck_scroll,
        max_scroll,
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(viewport));
    child.set_clip_rect(viewport);
    let ui = &mut child;
    let start = top - s.puck_scroll;
    for (offset, height, key) in [
        (0., buttons_height, "Buttons"),
        (second, tracking_height, "Tracking"),
        (third, screen_height, "Screen"),
    ] {
        card(ui, rect(left, start + offset, width, height));
        ui.painter().text(
            pos2(x, start + offset + layout::INSET),
            Align2::LEFT_TOP,
            l.t(key),
            t::semibold(d::PX_17),
            t::TEXT,
        );
    }

    // Buttons: each row opens the actions panel for that button.
    for (i, name) in PUCK_BUTTON_NAMES.iter().enumerate() {
        let r = rect(
            left + p::ROW_INSET,
            start + layout::ROW_TOP + i as f32 * pk::BUTTON_ROW,
            width - 2. * p::ROW_INSET,
            pk::BUTTON_ROW,
        );
        let index = PUCK_FIRST + i;
        let response = click(ui, r, ("puck-button", i), &l.t(name));
        if s.selected == Some(index) {
            ui.painter().rect_filled(r, t::CONTROL_RADIUS, t::ACCENT);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(r, t::CONTROL_RADIUS, t::interaction::WHITE_6);
        }
        let action = c.puck.button(i);
        let id = serde_json::to_value(&action)
            .ok()
            .and_then(|v| v["type"].as_str().map(String::from))
            .unwrap_or_else(|| "disabled".into());
        egui::Image::new(action_icon(&id)).tint(t::TEXT).paint_at(
            ui,
            egui::Rect::from_center_size(
                pos2(x + pk::BUTTON_ICON / 2., r.center().y),
                vec2(pk::BUTTON_ICON, pk::BUTTON_ICON),
            ),
        );
        ui.painter().text(
            pos2(x + pk::BUTTON_NAME_LEFT, r.center().y),
            Align2::LEFT_CENTER,
            l.t(name),
            t::font(d::PX_15),
            t::TEXT,
        );
        ui.painter().text(
            pos2(r.right() - layout::INSET + p::ROW_INSET, r.center().y),
            Align2::RIGHT_CENTER,
            l.t(&action_label(&action)),
            t::font(d::PX_14),
            if s.selected == Some(index) {
                t::TEXT
            } else {
                t::MUTED
            },
        );
        if response.clicked() {
            s.selected = if s.selected == Some(index) {
                None
            } else {
                Some(index)
            };
        }
    }

    // Tracking: absolute like the pen, or relative like a mouse.
    let rows = start + second + layout::ROW_TOP;
    if radio(ui, x, rows, &l.t("Absolute"), !relative) {
        c.puck.mode = PuckMode::Absolute;
    }
    if radio(ui, x, rows + pk::RADIO_STEP, &l.t("Relative"), relative) {
        c.puck.mode = PuckMode::Relative;
    }
    let hint_top = rows + 2. * pk::RADIO_STEP;
    wrapped(
        ui,
        rect(x, hint_top, inner, pk::HINT_HEIGHT),
        &l.t(if relative {
            RELATIVE_HINT
        } else {
            ABSOLUTE_HINT
        }),
        d::PX_13,
        t::MUTED,
    );
    if relative {
        let slider_width = inner.min(pk::SLIDER_WIDTH);
        let speed = &mut c.puck.relative;
        for (i, (label, value)) in [
            ("Speed", &mut speed.speed),
            ("Acceleration", &mut speed.acceleration),
        ]
        .into_iter()
        .enumerate()
        {
            *value = (*value).clamp(1, 7);
            crate::widgets::slider(
                ui,
                l,
                rect(
                    x,
                    hint_top + pk::HINT_HEIGHT + i as f32 * pk::SLIDER_HEIGHT,
                    slider_width,
                    pk::SLIDER_HEIGHT,
                ),
                label,
                "",
                value,
                1..=7,
                ("Slow", "Fast"),
            );
        }
    }

    // Screen: the pen's, the whole desktop or one monitor.
    let rows = start + third + layout::ROW_TOP;
    let screen = &mut c.puck.screen;
    if radio(
        ui,
        x,
        rows,
        &l.t("Same as pen"),
        *screen == PuckScreen::SameAsPen,
    ) {
        *screen = PuckScreen::SameAsPen;
    }
    if radio(
        ui,
        x,
        rows + pk::RADIO_STEP,
        &l.t("Map to all displays"),
        *screen == PuckScreen::AllDisplays,
    ) {
        *screen = PuckScreen::AllDisplays;
    }
    for (i, display) in displays.iter().enumerate() {
        let label = format!(
            "{} · {} ({}×{})",
            l.t("Display %s").replace("%s", &(i + 1).to_string()),
            display.name,
            display.width,
            display.height
        );
        let on = *screen == PuckScreen::Display(display.id.clone());
        if radio(ui, x, rows + (i + 2) as f32 * pk::RADIO_STEP, &label, on) {
            *screen = PuckScreen::Display(display.id.clone());
        }
    }

    if button(
        ui,
        rect(right - d::PX_176, start + reset, d::PX_176, d::PX_34),
        &l.t("Default"),
    ) {
        c.puck = tablet_config::PuckSettings::default();
        s.selected = None;
    }
}
