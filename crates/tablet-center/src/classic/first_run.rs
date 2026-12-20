//! First-run modal: offers Pan/Scroll on the pen's upper button and the
//! Pen/Mouse toggle on ExpressKey 1, showing what each does.
use crate::{
    i18n::Locale,
    theme::{self as t, first_run_layout as f},
    widgets::rect,
};
use egui::{pos2, vec2, Align2, Stroke, Ui};
use tablet_config::{ButtonAction, Config, KeyAction};

pub const TITLE: &str = "Two shortcuts to get started";
pub const TITLE_PEN: &str = "A shortcut to get started";
pub const INTRO: &str =
    "Turn on the ones you want. You can change them anytime on the Pen and ExpressKeys pages.";
pub const INTRO_PEN: &str = "Turn it on if you want it. You can change it anytime on the Pen page.";
pub const PAN_HELP: &str =
    "Hold the button and drag the pen to scroll pages and move around the canvas, in any app.";
pub const TOGGLE_HELP: &str = "Press it to switch the pen to mouse mode, for Wayland apps that do not detect the tablet but do work with a mouse. Press it again to go back to the pen.";

/// The two choices, both on until the user turns one off.
#[derive(Debug, Clone)]
pub struct State {
    pub pan_scroll: bool,
    pub pen_mouse: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            pan_scroll: true,
            pen_mouse: true,
        }
    }
}

/// Writes the choices into the config for `product`. Pan/Scroll off leaves a
/// middle click on the upper button; the toggle needs an ExpressKey.
pub fn apply(c: &mut Config, s: &State, product: u16) {
    c.pen.upper_button = if s.pan_scroll {
        ButtonAction::PanScroll
    } else {
        ButtonAction::MiddleClick
    };
    let keys = tablet_config::express_key_count(product);
    if s.pen_mouse && keys > 0 {
        c.grow_express_keys(keys);
        c.express_keys[0] = KeyAction::PenMouseToggle;
    }
}

/// Draws the modal over the window. Returns true once the user has answered:
/// Apply writes the choices, Not now and Escape keep the config as it is.
pub fn show(ui: &mut Ui, l: &Locale, c: &mut Config, s: &mut State, product: u16) -> bool {
    let has_keys = tablet_config::express_key_count(product) > 0;
    let cards = if has_keys { 2. } else { 1. };
    let bounds = crate::widgets::window(ui);
    let mut done = false;
    let layer = crate::widgets::layer(ui, egui::Order::Foreground, egui::Id::new("first-run"));
    egui::Area::new(layer.id)
        .order(layer.order)
        .constrain(false)
        .fixed_pos(bounds.min)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(bounds);
            crate::widgets::shifted_access(ui);
            ui.allocate_rect(bounds, egui::Sense::click());
            ui.painter().rect_filled(bounds, t::WINDOW_RADIUS, t::DIM);
            crate::widgets::mark_modal(ui.ctx());
            let inner = f::WIDTH - 2. * f::PAD;
            let intro = ui.fonts_mut(|fonts| {
                let intro = if has_keys { INTRO } else { INTRO_PEN };
                fonts.layout(l.t(intro), t::font(f::INTRO_SIZE), t::MUTED, inner)
            });
            let body = f::PAD
                + f::TITLE_HEIGHT
                + intro.size().y
                + f::INTRO_GAP
                + cards * f::CARD_HEIGHT
                + (cards - 1.) * f::CARD_GAP
                + f::BUTTONS_GAP
                + f::BUTTON_HEIGHT
                + f::PAD;
            let r = egui::Rect::from_center_size(bounds.center(), vec2(f::WIDTH, body));
            ui.painter().add(
                egui::epaint::Shadow {
                    offset: [0, f::SHADOW_Y],
                    blur: f::SHADOW_BLUR,
                    spread: 0,
                    color: t::DIALOG_SHADOW,
                }
                .as_shape(r, t::CARD_RADIUS),
            );
            ui.painter()
                .rect_filled(r, t::CARD_RADIUS, t::panel(ui.ctx()));
            let x = r.left() + f::PAD;
            let mut y = r.top() + f::PAD;
            ui.painter().text(
                pos2(x, y),
                Align2::LEFT_TOP,
                l.t(if has_keys { TITLE } else { TITLE_PEN }),
                t::semibold(f::TITLE_SIZE),
                t::TEXT,
            );
            y += f::TITLE_HEIGHT;
            let intro_height = intro.size().y;
            ui.painter().galley(pos2(x, y), intro, t::MUTED);
            y += intro_height + f::INTRO_GAP;

            let pan = rect(x, y, inner, f::CARD_HEIGHT);
            option(
                ui,
                l,
                pan,
                ("Pan/Scroll", l.t("Upper button"), PAN_HELP),
                &mut s.pan_scroll,
                |ui, area| pen_picture(ui, area, product),
            );
            if has_keys {
                let keys = rect(x, pan.bottom() + f::CARD_GAP, inner, f::CARD_HEIGHT);
                let key = format!("{} 1", l.t("ExpressKey"));
                option(
                    ui,
                    l,
                    keys,
                    ("Pen/Mouse toggle", key, TOGGLE_HELP),
                    &mut s.pen_mouse,
                    |ui, area| keys_picture(ui, area, product),
                );
            }

            let apply_text = l.t("Apply");
            let later_text = l.t("Not now");
            let width = |text: &str| {
                ui.fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(text.to_owned(), t::font(f::BUTTON_TEXT), t::TEXT)
                        .size()
                        .x
                }) + 2. * f::BUTTON_PAD
            };
            let (apply_w, later_w) = (width(&apply_text), width(&later_text));
            let top = r.bottom() - f::PAD - f::BUTTON_HEIGHT;
            let accept = crate::classic::settings::modal_button(
                ui,
                rect(r.right() - f::PAD - apply_w, top, apply_w, f::BUTTON_HEIGHT),
                &apply_text,
                true,
            );
            let later = crate::classic::settings::modal_button(
                ui,
                rect(
                    r.right() - f::PAD - apply_w - f::BUTTON_GAP - later_w,
                    top,
                    later_w,
                    f::BUTTON_HEIGHT,
                ),
                &later_text,
                false,
            );
            if accept.clicked() {
                apply(c, s, product);
                done = true;
            }
            if later.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = true;
            }
        });
    done
}

/// One choice: its picture on the left, name, where it goes, help and switch.
fn option(
    ui: &mut Ui,
    l: &Locale,
    r: egui::Rect,
    (name, place, help): (&str, String, &str),
    on: &mut bool,
    picture: impl FnOnce(&Ui, egui::Rect),
) {
    let response = crate::widgets::click(ui, r, ("first-run", name), &l.t(name));
    if response.clicked() {
        *on = !*on;
    }
    ui.painter().rect(
        r,
        t::CARD_RADIUS,
        t::RAISED,
        Stroke::new(f::CARD_BORDER, if *on { t::ACCENT } else { t::RAISED }),
        egui::StrokeKind::Inside,
    );
    let art = rect(
        r.left() + f::CARD_PAD,
        r.top() + f::CARD_PAD,
        f::PICTURE_WIDTH,
        r.height() - 2. * f::CARD_PAD,
    );
    ui.painter().rect_filled(art, t::CONTROL_RADIUS, t::BG);
    picture(ui, art);
    let x = art.right() + f::CARD_PAD;
    let switch_x = r.right() - f::CARD_PAD - f::SWITCH_WIDTH;
    let text_w = switch_x - f::CARD_PAD - x;
    ui.painter().text(
        pos2(x, art.top()),
        Align2::LEFT_TOP,
        l.t(name),
        t::semibold(f::NAME_SIZE),
        t::TEXT,
    );
    ui.painter().text(
        pos2(x, art.top() + f::PLACE_TOP),
        Align2::LEFT_TOP,
        place,
        t::font(f::PLACE_SIZE),
        t::ACCENT,
    );
    let help =
        ui.fonts_mut(|fonts| fonts.layout(l.t(help), t::font(f::HELP_SIZE), t::MUTED, text_w));
    ui.painter()
        .galley(pos2(x, art.top() + f::HELP_TOP), help, t::MUTED);
    crate::classic::devices::draw_switch(ui, switch_x, art.top(), *on, ("first-run", name));
}

/// The pen lying on its side, tip left, with its upper button lit and the
/// four-way arrows of Pan/Scroll above it.
fn pen_picture(ui: &Ui, area: egui::Rect, product: u16) {
    use t::pen_layout as p;
    let (key, bytes) = crate::shared::pen_art(product);
    let long = area.width() * f::PEN_LENGTH;
    let size = vec2(long * p::ART_SOURCE_WIDTH / p::ART_SOURCE_HEIGHT, long);
    let center = area.center() + vec2(0., f::PEN_DROP);
    let upright = egui::Rect::from_center_size(center, size);
    let angle = std::f32::consts::FRAC_PI_2;
    crate::assets::artwork_rotated(ui, &format!("first-run-{key}"), bytes, upright, angle);
    let (fx, fy) = crate::shared::pen_spots(product)[0];
    let spot = pos2(
        upright.left() + upright.width() * fx,
        upright.top() + upright.height() * fy,
    );
    let spot = center + egui::emath::Rot2::from_angle(angle) * (spot - center);
    ui.painter()
        .circle_stroke(spot, f::SPOT_RADIUS, Stroke::new(f::SPOT_STROKE, t::ACCENT));
    ui.painter().line_segment(
        [spot - vec2(0., f::SPOT_RADIUS), spot - vec2(0., f::LEAD)],
        Stroke::new(f::SPOT_STROKE, t::ACCENT),
    );
    egui::Image::new(crate::classic::devices::action_icon("pan_scroll"))
        .tint(t::ACCENT)
        .paint_at(
            ui,
            egui::Rect::from_center_size(
                spot - vec2(0., f::LEAD + f::ICON / 2.),
                vec2(f::ICON, f::ICON),
            ),
        );
}

/// A row of ExpressKeys with the first lit, over pen ⇄ mouse.
fn keys_picture(ui: &Ui, area: egui::Rect, product: u16) {
    let count = tablet_config::express_key_count(product).min(4) as f32;
    let row = count * f::KEY_WIDTH + (count - 1.) * f::KEY_GAP;
    let left = area.center().x - row / 2.;
    let top = area.top() + f::KEYS_TOP;
    for i in 0..count as usize {
        let key = rect(
            left + i as f32 * (f::KEY_WIDTH + f::KEY_GAP),
            top,
            f::KEY_WIDTH,
            f::KEY_HEIGHT,
        );
        if i == 0 {
            ui.painter().rect_filled(key, f::KEY_RADIUS, t::ACCENT);
        } else {
            ui.painter().rect_stroke(
                key,
                f::KEY_RADIUS,
                Stroke::new(f::SPOT_STROKE, t::KEY_RING),
                egui::StrokeKind::Inside,
            );
        }
    }
    let y = area.top() + f::MODES_TOP;
    let gap = f::MODES_GAP;
    for (dx, icon) in [(-gap, "mode-pen"), (gap, "mode-mouse")] {
        egui::Image::new(crate::icons::source(icon))
            .tint(t::TEXT)
            .paint_at(
                ui,
                egui::Rect::from_center_size(pos2(area.center().x + dx, y), vec2(f::ICON, f::ICON)),
            );
    }
    // Two opposite arrows between the modes.
    let stroke = Stroke::new(f::SPOT_STROKE, t::ACCENT);
    let half = gap - f::ICON / 2. - f::ARROW_INSET;
    for (dy, dir) in [(-f::ARROW_SPREAD, 1.), (f::ARROW_SPREAD, -1.)] {
        let a = pos2(area.center().x - half * dir, y + dy);
        let b = pos2(area.center().x + half * dir, y + dy);
        ui.painter().line_segment([a, b], stroke);
        ui.painter()
            .line_segment([b, b - vec2(f::ARROW_HEAD * dir, f::ARROW_HEAD)], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_sets_both_shortcuts_where_the_tablet_has_keys() {
        let mut c = Config::default();
        apply(&mut c, &State::default(), 0x0374);
        assert_eq!(c.pen.upper_button, ButtonAction::PanScroll);
        assert_eq!(c.express_keys[0], KeyAction::PenMouseToggle);
    }

    #[test]
    fn declined_choices_and_keyless_tablets() {
        let mut c = Config::default();
        let s = State {
            pan_scroll: false,
            pen_mouse: false,
        };
        apply(&mut c, &s, 0x0374);
        assert_eq!(c.pen.upper_button, ButtonAction::MiddleClick);
        assert_eq!(c.express_keys[0], KeyAction::Disabled);
        // Wacom One 12 has no ExpressKeys: only Pan/Scroll applies.
        let mut c = Config::default();
        let before = c.express_keys.clone();
        apply(&mut c, &State::default(), 0x03ce);
        assert_eq!(c.express_keys, before);
    }
}
