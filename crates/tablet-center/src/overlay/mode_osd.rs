//! Non-interactive mode transition card shared by the native host and screenshots.
use crate::{classic::shortcuts::paint_radial_button, i18n::Locale, icons, theme};
use egui::{emath::easing, pos2, FontFamily, FontId, Rect, Stroke, Ui, Vec2};
use tablet_config::PenMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct ModeOsd {
    pub from: PenMode,
    pub to: PenMode,
}

impl ModeOsd {
    pub fn parse(line: &str) -> Option<Self> {
        #[derive(serde::Deserialize)]
        #[serde(tag = "name", rename_all = "snake_case")]
        enum Request {
            ModeOsd(ModeOsd),
        }
        let Request::ModeOsd(mode) = serde_json::from_str(line).ok()?;
        (mode.from != mode.to).then_some(mode)
    }
}

/// The notice GnomeKit shows instead of the card: a theme icon and the new
/// mode's name, translated.
pub fn mode_notice(locale: &Locale, modes: ModeOsd) -> (&'static str, String) {
    let icon = match modes.to {
        PenMode::Pen => "input-tablet-symbolic",
        PenMode::Mouse | PenMode::Relative => "input-mouse-symbolic",
    };
    (icon, locale.t(mode_content(modes.to).0).to_string())
}

fn mode_content(mode: PenMode) -> (&'static str, &'static str) {
    match mode {
        PenMode::Pen => ("Pen", "mode-pen"),
        PenMode::Mouse => ("Mouse", "mode-mouse"),
        PenMode::Relative => ("Relative", "mode-relative"),
    }
}

pub fn draw_mode_osd(ui: &mut Ui, locale: &Locale, modes: ModeOsd, elapsed: f32) {
    use theme::mode_osd as t;

    let opening = easing::quadratic_out((elapsed / t::SHOW_TIME).clamp(0., 1.));
    let closing = ((elapsed - t::FADE_AT) / t::HIDE_TIME).clamp(0., 1.);
    let zoom = egui::lerp(t::START_SCALE..=1., opening);
    let center = ui.ctx().content_rect().center();
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mode-osd"));
    let mut card = ui.new_child(egui::UiBuilder::new().layer_id(layer));
    card.ctx().set_transform_layer(
        layer,
        egui::emath::TSTransform::from_translation(center.to_vec2() * (1. - zoom))
            * egui::emath::TSTransform::from_scaling(zoom),
    );
    card.set_opacity(opening * (1. - easing::quadratic_in(closing)));
    let rect = Rect::from_center_size(center, t::SIZE);
    card.painter().rect(
        rect,
        t::RADIUS,
        t::FILL,
        Stroke::new(t::BORDER_WIDTH, t::BORDER),
        egui::StrokeKind::Inside,
    );

    let (from, from_icon) = mode_content(modes.from);
    let (to, to_icon) = mode_content(modes.to);
    let y = rect.top() + t::ICON_CENTER_Y;
    let pop = ((elapsed - t::SHOW_TIME) / t::POP_TIME).clamp(0., 1.);
    let progress = pop * pop * (3. - 2. * pop);
    let active = progress >= 0.5;
    let pulse = t::POP_SCALE * (std::f32::consts::TAU * pop).sin();
    let tint = |v| t::PREVIOUS_ICON.lerp_to_gamma(theme::TEXT, v);
    for (x, scale, icon, active, color) in [
        (
            center.x - t::BUTTON_OFFSET,
            1. + pulse.max(0.),
            from_icon,
            !active,
            tint(1. - progress),
        ),
        (
            center.x + t::BUTTON_OFFSET,
            1. - pulse.min(0.),
            to_icon,
            active,
            tint(progress),
        ),
    ] {
        let at = pos2(x, y);
        paint_radial_button(card.painter(), at, t::BUTTON_RADIUS * scale, scale, active);
        egui::Image::new(icons::source(icon)).tint(color).paint_at(
            &card,
            Rect::from_center_size(at, Vec2::splat(theme::radial::ACTIVE_ICON * scale)),
        );
    }

    let arrow = pos2(center.x - (1. - progress) * t::ARROW_TRAVEL, y);
    egui::Image::new(icons::source("mode-arrow"))
        .tint(theme::TEXT)
        .paint_at(
            &card,
            Rect::from_center_size(arrow, Vec2::splat(t::ARROW_SIZE)),
        );

    // The embedded Roboto subset has no arrow glyph.
    let left = card.painter().layout_no_wrap(
        locale.t(from),
        FontId::proportional(t::FONT),
        tint(1. - progress),
    );
    let right = card.painter().layout_no_wrap(
        locale.t(to),
        FontId::new(t::FONT, FontFamily::Name("bold".into())),
        tint(progress),
    );
    let mid = pos2(
        center.x + (left.size().x - right.size().x) / 2.,
        rect.top() + t::LABEL_CENTER_Y,
    );
    let gap = t::FONT / 2. + theme::SPACE_6;
    let left_pos = pos2(mid.x - gap - left.size().x, mid.y - left.size().y / 2.);
    let right_pos = pos2(mid.x + gap, mid.y - right.size().y / 2.);
    card.painter().galley(left_pos, left, theme::TEXT);
    card.painter().galley(right_pos, right, theme::TEXT);
    egui::Image::new(icons::source("mode-arrow"))
        .tint(theme::TEXT)
        .paint_at(&card, Rect::from_center_size(mid, Vec2::splat(t::FONT)));
}
