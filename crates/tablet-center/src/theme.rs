//! Classic CSS tokens and layout measurements.
use egui::{Color32, FontFamily, FontId};
pub const BG: Color32 = Color32::from_gray(36);
pub const LINE: Color32 = Color32::from_gray(58);
pub const PANEL: Color32 = Color32::from_gray(46);
pub const VIEW: Color32 = Color32::from_gray(30);
pub const RAISED: Color32 = Color32::from_gray(56);
pub const TRACK: Color32 = Color32::from_gray(74);
pub const TEXT: Color32 = Color32::WHITE;
pub const MUTED: Color32 = Color32::from_gray(168);
pub const FAINT: Color32 = Color32::from_gray(112);
pub const ACCENT: Color32 = Color32::from_rgb(0, 125, 255);

// Glass: the sidebar lets more of the blur through than the content.
const GLASS_ALPHA: u8 = 194;
const CONTENT_GLASS_ALPHA: u8 = 228;
const SIDEBAR_GLASS_ALPHA: u8 = 140;
const BG_GLASS: Color32 = with_alpha(BG, CONTENT_GLASS_ALPHA);
const SIDEBAR_GLASS: Color32 = with_alpha(PANEL, SIDEBAR_GLASS_ALPHA);
const PANEL_GLASS: Color32 = with_alpha(PANEL, GLASS_ALPHA);
const GLASS_ID: &str = "background-glass";

pub fn glass(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(egui::Id::new(GLASS_ID)).unwrap_or(false))
}

pub fn set_glass(ctx: &egui::Context, on: bool) {
    if glass(ctx) != on {
        ctx.data_mut(|data| data.insert_temp(egui::Id::new(GLASS_ID), on));
        ctx.request_repaint();
    }
}

pub fn background(ctx: &egui::Context) -> Color32 {
    if glass(ctx) {
        BG_GLASS
    } else {
        BG
    }
}

pub fn sidebar(ctx: &egui::Context) -> Color32 {
    if glass(ctx) {
        SIDEBAR_GLASS
    } else {
        PANEL
    }
}

pub fn panel(ctx: &egui::Context) -> Color32 {
    if glass(ctx) {
        PANEL_GLASS
    } else {
        PANEL
    }
}

const fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(color.r(), color.g(), color.b(), alpha)
}

const fn accent_alpha(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(ACCENT.r(), ACCENT.g(), ACCENT.b(), alpha)
}

// Composite the accent over an opaque surface in sRGB.
const fn accent_over(base: Color32, alpha: u8) -> Color32 {
    const fn mix(base: u8, accent: u8, alpha: u8) -> u8 {
        ((base as u16 * (255 - alpha as u16) + accent as u16 * alpha as u16 + 127) / 255) as u8
    }
    Color32::from_rgb(
        mix(base.r(), ACCENT.r(), alpha),
        mix(base.g(), ACCENT.g(), alpha),
        mix(base.b(), ACCENT.b(), alpha),
    )
}
pub const THUMB: Color32 = Color32::from_gray(246);
pub const RING: Color32 = Color32::from_rgba_premultiplied(89, 89, 89, 89);
pub const GREEN: Color32 = Color32::from_rgb(51, 209, 122);
pub const CHIP: Color32 = accent_over(PANEL, 57);
pub const HIGHLIGHT: Color32 = Color32::from_gray(78);
pub const CLEAR: Color32 = Color32::TRANSPARENT;
/// Light under the dark pen and tablet pictures in dark mode.
pub const DEVICE_GLOW: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
/// Farthest the device glow reaches past the picture.
pub const GLOW_SPREAD: f32 = 56.;
pub const TITLE_HEIGHT: f32 = 40.;
/// Page coordinate origin: pages keep the original 116 px header layout.
pub const HEADER: f32 = 116.;
/// Height of the title bar, the only header left above the pages.
pub const TITLE_BAR: f32 = 44.;
/// Pages are drawn shifted up by this, so they start under the title bar.
pub const PAGE_SHIFT: f32 = HEADER - TITLE_BAR;
pub const SIDEBAR: f32 = 200.;
pub const CONTENT_PAD: f32 = 28.;
pub const CARD_WIDTH: f32 = 320.;
pub const CARD_RADIUS: u8 = 12;
pub const PEN_MAX: f32 = 460.;
pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub const DEVICE: Color32 = Color32::from_gray(62);

pub const STROKE: Color32 = Color32::from_gray(232);

// Shared CSS spacing and small control dimensions.
pub const SPACE_2: f32 = 2.0;
pub const SPACE_3: f32 = 3.0;
pub const SPACE_4: f32 = 4.0;
pub const SPACE_5: f32 = 5.0;
pub const SPACE_6: f32 = 6.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_9: f32 = 9.0;
pub const SPACE_10: f32 = 10.0;
pub const SPACE_11: f32 = 11.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_13: f32 = 13.0;
pub const SPACE_14: f32 = 14.0;
pub const SPACE_15: f32 = 15.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_17: f32 = 17.0;
pub const SPACE_18: f32 = 18.0;
pub const SPACE_20: f32 = 20.0;
pub const SPACE_21: f32 = 21.0;
pub const SPACE_22: f32 = 22.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_25: f32 = 25.0;
pub const SPACE_26: f32 = 26.0;
pub const SPACE_32: f32 = 32.0;
pub const SPACE_36: f32 = 36.0;
pub const SPACE_39: f32 = 39.0;
pub const SPACE_40: f32 = 40.0;
pub const SPACE_44: f32 = 44.0;
pub const SPACE_45: f32 = 45.0;
pub const SPACE_49: f32 = 49.0;
pub const SPACE_55_HALF: f32 = 55.5;
pub const SPACE_56: f32 = 56.0;
pub const SPACE_60: f32 = 60.0;
pub const SPACE_66: f32 = 66.0;
pub const SPACE_76: f32 = 76.0;
pub const SPACE_88: f32 = 88.0;
pub const SPACE_91: f32 = 91.0;

/// Dimensions from the original frame CSS.
pub mod frame_layout {
    pub const BLUR_REGION_BAND: i32 = 2;
    pub const LOGO_LEFT: f32 = 17.0;
    pub const INNER_RADIUS: f32 = 11.0;
    pub const LOGO_SIZE: f32 = 20.0;
    pub const TITLE_LEFT: f32 = 45.0;
    pub const CAPTION_RADIUS: f32 = 13.0;
    pub const CAPTION_RESERVED: f32 = 105.0;
    pub const CAPTION_RIGHT: f32 = 86.0;
    pub const CAPTION_STEP: f32 = 32.0;
    pub const CAPTION_Y: f32 = 21.0;
    pub const CAPTION_SIZE: f32 = 26.0;
    pub const CAPTION_ICON: f32 = 14.0;
    pub const MAXIMIZE_TOP: f32 = 18.0;
    /// Resize grip along each window edge.
    pub const EDGE: f32 = 8.0;
    /// Resize grip at each window corner.
    pub const CORNER: f32 = 16.0;
    pub const PLACEHOLDER_LEFT: f32 = 260.0;
    pub const PLACEHOLDER_TOP: f32 = 240.0;
    pub const RELEASE_DISTANCE: f32 = 10000.0;
}

/// Dimensions from the original sidebar CSS.
pub mod sidebar_layout {
    pub const DEFAULT_WIDTH: f32 = 256.;
    pub const MAX_WIDTH: f32 = 320.;
    pub const MIN_CONTENT: f32 = 600.;
    pub const GRIP: f32 = 8.;
    pub const LEFT: f32 = 13.0;
    pub const DEVICE_TOP: f32 = 126.0;
    pub const ITEM_WIDTH: f32 = 175.0;
    pub const DEVICE_HEIGHT: f32 = 44.0;
    pub const DEVICE_IMAGE_LEFT: f32 = 21.0;
    pub const DEVICE_IMAGE_TOP: f32 = 132.0;
    pub const DEVICE_IMAGE_WIDTH: f32 = 40.0;
    pub const DEVICE_IMAGE_HEIGHT: f32 = 32.0;
    pub const DEVICE_LABEL_LEFT: f32 = 71.0;
    pub const DEVICE_LABEL_RIGHT_PAD: f32 = 8.0;
    pub const DEVICE_LABEL_TOP: f32 = 137.0;
    pub const DEVICE_FONT: f32 = 17.0;
    pub const DEVICE_FONT_MIN: f32 = 14.0;
    pub const DEVICE_FONT_STEP: f32 = 0.5;
    pub const ITEM_TOP: f32 = 178.0;
    pub const ITEM_STEP: f32 = 42.4;
    pub const ITEM_HEIGHT: f32 = 41.0;
    /// Update-available dot at the right of the Settings item.
    pub const BADGE_RADIUS: f32 = 4.5;
    pub const BADGE_RIGHT: f32 = 18.0;
    pub const ICON_LEFT: f32 = 25.0;
    pub const ICON_SIZE: f32 = 22.0;
    pub const LABEL_LEFT: f32 = 59.0;
    /// Space kept between a label and the item's right edge.
    pub const LABEL_PAD: f32 = 8.0;
    pub const FONT: f32 = 16.0;
    /// Devices | Shortcuts switch above the navigation.
    pub const SWITCH_TOP: f32 = 54.0;
    pub const SWITCH_HEIGHT: f32 = 62.0;
    pub const SWITCH_RADIUS: u8 = 10;
    pub const SWITCH_PAD: f32 = 3.0;
    pub const SWITCH_GAP: f32 = 4.0;
    pub const SWITCH_ICON: f32 = 22.0;
    pub const SWITCH_ICON_TOP: f32 = 7.0;
    pub const SWITCH_LABEL_TOP: f32 = 42.0;
    pub const SWITCH_FONT: f32 = 12.5;
    /// Settings row pinned to the bottom, under a divider.
    pub const FOOTER: f32 = 74.0;
    pub const FOOTER_ITEM_TOP: f32 = 10.0;
    /// Installed version in the bottom-right corner, under Settings.
    pub const VERSION_FONT: f32 = 10.5;
    pub const VERSION_RIGHT: f32 = 14.0;
    pub const VERSION_BOTTOM: f32 = 7.0;
}

/// Dimensions from the original control CSS.
pub mod control_layout {
    pub const HEADING_TRACKING: f32 = 0.72;
    /// Font scale for labels wrapped to two lines because they do not fit.
    pub const WRAP_SCALE: f32 = 0.875;
    /// Gap between a label and its trailing help icon or chip edge.
    pub const LABEL_GAP: f32 = 10.0;
    pub const LABEL_FONT: f32 = 15.0;
    pub const HELP_GAP: f32 = 26.5;
    pub const HELP_CENTER_Y: f32 = 10.0;
    pub const HELP_RADIUS: f32 = 9.0;
    pub const HELP_STROKE: f32 = 1.5;
    pub const HELP_TARGET: f32 = 20.0;
    pub const HELP_WIDTH: f32 = 260.0;
    pub const THUMB_INSET: f32 = 13.0;
    pub const TRACK_TOP: f32 = 36.5;
    pub const SLIDER_TARGET_TOP: f32 = 26.0;
    pub const SLIDER_TARGET_HEIGHT: f32 = 25.0;
    pub const THUMB_DIAMETER: f32 = 22.0;
    pub const THUMB_CENTER_Y: f32 = 39.0;
    pub const RING_RADIUS: f32 = 9.0;
    pub const DOT_RADIUS: f32 = 6.0;
    pub const TICK_INSET: f32 = 10.5;
    pub const TICK_INSETS: f32 = 21.0;
    pub const TICKS_Y: f32 = 55.5;
    pub const SCALE_TOP: f32 = 66.0;
    /// Single-line text boxes: one look for every dialog and page.
    pub const FIELD_FONT: f32 = 15.0;
    pub const FIELD_PAD_X: f32 = 12.0;
    pub const FIELD_RADIUS: u8 = 8;
}

/// Mouse (puck) page: a column of cards like the mapping page, beside the
/// actions panel on the right.
pub mod puck_layout {
    /// Widest the card column grows.
    pub const COLUMN_MAX: f32 = 560.0;
    /// Gap between the column and the open actions panel.
    pub const PANEL_GAP: f32 = 24.0;
    pub const BUTTON_ROW: f32 = 44.0;
    pub const BUTTON_ICON: f32 = 20.0;
    /// Button name left of its action, from the icon's left edge.
    pub const BUTTON_NAME_LEFT: f32 = 32.0;
    pub const RADIO_STEP: f32 = 29.0;
    pub const HINT_HEIGHT: f32 = 50.0;
    pub const SLIDER_WIDTH: f32 = 320.0;
    /// One slider with its end labels, plus the gap to the next.
    pub const SLIDER_HEIGHT: f32 = 100.0;
    pub const CARD_BOTTOM: f32 = 18.0;
}

/// First-run modal: two option cards, each a picture beside its text.
pub mod first_run_layout {
    pub const WIDTH: f32 = 620.0;
    pub const PAD: f32 = 28.0;
    pub const TITLE_SIZE: f32 = 22.0;
    pub const TITLE_HEIGHT: f32 = 38.0;
    pub const INTRO_SIZE: f32 = 14.0;
    pub const INTRO_GAP: f32 = 20.0;
    pub const CARD_HEIGHT: f32 = 150.0;
    pub const CARD_GAP: f32 = 14.0;
    pub const CARD_PAD: f32 = 16.0;
    pub const CARD_BORDER: f32 = 1.5;
    pub const PICTURE_WIDTH: f32 = 170.0;
    pub const SWITCH_WIDTH: f32 = 52.0;
    pub const NAME_SIZE: f32 = 17.0;
    pub const PLACE_TOP: f32 = 25.0;
    pub const PLACE_SIZE: f32 = 13.0;
    pub const HELP_TOP: f32 = 50.0;
    pub const HELP_SIZE: f32 = 14.0;
    pub const BUTTONS_GAP: f32 = 24.0;
    pub const BUTTON_HEIGHT: f32 = 34.0;
    pub const BUTTON_PAD: f32 = 18.0;
    pub const BUTTON_GAP: f32 = 8.0;
    pub const BUTTON_TEXT: f32 = 15.0;
    pub const SHADOW_Y: i8 = 20;
    pub const SHADOW_BLUR: u8 = 50;
    /// Pen length as a share of the picture width, and its drop below centre.
    pub const PEN_LENGTH: f32 = 0.9;
    pub const PEN_DROP: f32 = 22.0;
    pub const SPOT_RADIUS: f32 = 7.0;
    pub const SPOT_STROKE: f32 = 1.5;
    /// Leader from the lit button up to the Pan/Scroll arrows.
    pub const LEAD: f32 = 22.0;
    pub const ICON: f32 = 26.0;
    pub const KEYS_TOP: f32 = 28.0;
    pub const KEY_WIDTH: f32 = 30.0;
    pub const KEY_HEIGHT: f32 = 16.0;
    pub const KEY_GAP: f32 = 6.0;
    pub const KEY_RADIUS: u8 = 8;
    pub const MODES_TOP: f32 = 84.0;
    /// Pen and mouse icons sit this far either side of the centre.
    pub const MODES_GAP: f32 = 42.0;
    pub const ARROW_INSET: f32 = 8.0;
    pub const ARROW_SPREAD: f32 = 4.0;
    pub const ARROW_HEAD: f32 = 4.0;
}

/// Dimensions from the original pen CSS.
pub mod pen_layout {
    pub const STRIP_TOP: f32 = 144.0;
    /// Hold time card: shared slider, then its description.
    pub const HOLD_SLIDER_HEIGHT: f32 = 82.0;
    pub const HOLD_NOTE_TOP: f32 = 120.0;
    /// Actions panel on the right while a pen button is selected.
    pub const PANEL_WIDTH: f32 = 300.0;
    /// ExpressKeys page: tablet art beside its key callouts.
    pub const KEYS_ART_WIDTH: f32 = 340.0;
    pub const KEYS_ART_MIN_WIDTH: f32 = 180.0;
    pub const INTUOS_ART_RATIO: f32 = 351.17 / 440.0;
    pub const KEYS_ART_RATIO: f32 = 360.0 / 560.0;
    pub const KEYS_DEFAULT_GAP: f32 = 24.0;
    pub const PANEL_INSET: f32 = 18.0;
    pub const PANEL_TITLE_TOP: f32 = 16.0;
    pub const PANEL_SUBTITLE_TOP: f32 = 42.0;
    pub const PANEL_HEADER: f32 = 70.0;
    pub const PANEL_CLOSE: f32 = 28.0;
    pub const PANEL_HEADING_STEP: f32 = 32.0;
    /// Space above every group heading but the first.
    pub const PANEL_GROUP_GAP: f32 = 16.0;
    pub const ROW_INSET: f32 = 8.0;
    pub const CALLOUT_REACH: f32 = 72.0;
    pub const CALLOUT_BEND: f32 = 24.0;
    pub const CALLOUT_WIDTH: f32 = 200.0;
    pub const CALLOUT_BOTTOM: f32 = 12.0;
    pub const CALLOUT_GAP: f32 = 10.0;
    pub const CALLOUT_PAD: f32 = 14.0;
    pub const CALLOUT_NAME_TOP: f32 = 10.0;
    pub const CALLOUT_ACTION_TOP: f32 = 32.0;
    pub const CALLOUT_ICON: f32 = 20.0;
    pub const CALLOUT_CHEVRON_ROOM: f32 = 30.0;
    pub const SPOT_RADIUS: f32 = 7.0;
    pub const SPOT_STROKE: f32 = 1.5;
    pub const CONTENT_RIGHT: f32 = 28.0;
    pub const STRIP_HEIGHT: f32 = 54.0;
    pub const STRIP_HEADING_TOP: f32 = 158.0;
    pub const CHIP_LEFT: f32 = 119.0;
    pub const CHIP_TOP: f32 = 147.0;
    pub const CHIP_WIDTH: f32 = 118.0;
    pub const CHIP_HEIGHT: f32 = 36.0;
    pub const ART_SOURCE_WIDTH: f32 = 131.0;
    pub const BUTTON_LEAD_MAX: f32 = 140.0;
    pub const CHIP_GRID_BOTTOM: f32 = 167.0;
    pub const STRIP_LABEL_TOP: f32 = 156.0;
    pub const ADD_RIGHT: f32 = 159.0;
    pub const STRIP_BUTTON_TOP: f32 = 154.0;
    pub const REMOVE_RIGHT: f32 = 120.0;
    pub const ACTIVE_BORDER_RIGHT: f32 = 93.5;
    pub const ACTIVE_BORDER_BOTTOM: f32 = 174.0;
    pub const ACTIVE_DOT_RIGHT: f32 = 79.5;
    pub const ACTIVE_DOT_Y: f32 = 165.5;
    pub const LEAD_DOT_RADIUS: f32 = 3.5;
    pub const ACTIVE_LABEL_RIGHT: f32 = 69.0;
    pub const ART_RESERVED_HEIGHT: f32 = 270.0;
    pub const PAGE_TOP: f32 = 210.0;
    pub const PAGE_BOTTOM_RESERVED: f32 = 211.0;
    pub const CANVAS_RESERVED_HEIGHT: f32 = 700.0;
    pub const CANVAS_MIN_HEIGHT: f32 = 88.0;
    pub const CANVAS_MAX_HEIGHT: f32 = 176.0;
    pub const COMPACT_CONTENT_HEIGHT: f32 = 819.0 + SLIDER_STEP;
    pub const COLUMN_GAP: f32 = 44.0;
    pub const ART_SOURCE_HEIGHT: f32 = 1599.0;
    pub const ART_RIGHT_RATIO: f32 = 0.12;
    pub const UPPER_Y_RATIO: f32 = 0.645;
    pub const BUTTON_X_RATIO: f32 = 0.4;
    pub const LOWER_Y_RATIO: f32 = 0.735;
    pub const TIP_Y_RATIO: f32 = 0.975;
    pub const TIP_X_RATIO: f32 = 0.49;
    pub const PRO_PEN_BOUNDS: [f32; 4] = [2. / 655., 0., 651. / 655., 6820. / 7995.];
    pub const ONE_PEN_BOUNDS: [f32; 4] = [49. / 524., 43. / 6396., 426. / 524., 6310. / 6396.];
    pub const PRO_PEN_SPOTS: [(f32, f32); 3] = [(0.47, 0.594), (0.47, 0.655), (0.50, 0.852)];
    pub const ONE_PEN_SPOTS: [(f32, f32); 3] = [(0.50, 0.69), (0.50, 0.735), (0.50, 0.991)];
    /// Intuos 2015 pen (LP-190) on its 524×6396 canvas.
    pub const INTUOS_2015_PEN_BOUNDS: [f32; 4] =
        [7. / 524., 817. / 6396., 510. / 524., 5571. / 6396.];
    pub const INTUOS_2015_PEN_SPOTS: [(f32, f32); 3] =
        [(0.459, 0.682), (0.459, 0.754), (0.503, 0.99)];
    pub const GRIP_PEN_BUTTON_X_RATIO: f32 = 57.5 / 131.0;
    pub const GRIP_PEN_UPPER_Y_RATIO: f32 = 1024.0 / 1599.0;
    pub const GRIP_PEN_LOWER_Y_RATIO: f32 = 1173.0 / 1599.0;
    pub const GRIP_PEN_TIP_X_RATIO: f32 = 65.5 / 131.0;
    pub const GRIP_PEN_TIP_Y_RATIO: f32 = 1590.0 / 1599.0;
    pub const LABEL_RESERVED: f32 = 170.0;
    pub const MIN_LEAD: f32 = 30.0;
    pub const TIP_SPOT_THRESHOLD: f32 = 0.9;
    pub const TIP_LEAD_MAX: f32 = 150.0;
    pub const TEST_CHROME_HEIGHT: f32 = 97.0;
    pub const CARD_INSET: f32 = 19.0;
    pub const CANVAS_TOP: f32 = 45.0;
    pub const CARD_INNER_WIDTH: f32 = 282.0;
    pub const STROKE_MIN: f32 = 1.5;
    pub const STROKE_RANGE: f32 = 32.;
    pub const LIGHT_INK: egui::Color32 = egui::Color32::from_gray(108);
    pub const INK_LIFETIME: std::time::Duration = std::time::Duration::from_secs(6);
    pub const PRESSURE_SMOOTHING: f32 = 0.6;
    pub const CARD_GAP: f32 = 28.0;
    const SLIDER_STEP: f32 = THIRD_SLIDER_TOP - SECOND_SLIDER_TOP;
    pub const TIP_HEIGHT: f32 = 341.0 + SLIDER_STEP;
    pub const FIRST_SLIDER_TOP: f32 = 46.0;
    pub const SLIDER_HEIGHT: f32 = 83.0;
    pub const SECOND_SLIDER_TOP: f32 = 142.5;
    pub const THIRD_SLIDER_TOP: f32 = 239.0;
    pub const FOURTH_SLIDER_TOP: f32 = THIRD_SLIDER_TOP + SLIDER_STEP;
    pub const MODE_TOP: f32 = 369.0 + SLIDER_STEP;
    pub const MODE_HEIGHT: f32 = 37.0;
    pub const MODE_ITEM_HEIGHT: f32 = 31.0;
    pub const HINT_LINE_HEIGHT: f32 = 18.85;
    pub const MODE_HINT_TOP: f32 = 92.0;
    pub const RESTORE_LEFT: f32 = 198.0;
    pub const RESTORE_TOP: f32 = 161.0;
    pub const RESTORE_WIDTH: f32 = 122.0;
    pub const RESTORE_HEIGHT: f32 = 32.0;
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Tall enough for the tablet, pen and ExpressKeys art without scrolling.
pub const WINDOW_SIZE: [f32; 2] = [1100., 880.];
/// Largest share of the monitor the first window may take.
pub const WINDOW_SCREEN_SHARE: f32 = 0.9;
pub const WINDOW_MIN: [f32; 2] = [800., 600.];
pub const TEXT_GAMMA: f32 = 0.86;
pub const RADIUS: u8 = 8;
pub const CONTROL_RADIUS: u8 = 6;
pub const PILL_RADIUS: u8 = 18;
pub const BORDER: f32 = 1.;

pub const SQUARE: u8 = 0;
pub const TRACK_RADIUS: u8 = 3;
pub const INNER_RADIUS: u8 = 11;
pub const WINDOW_RADIUS: u8 = 12;

// Device page colors from style.css and native browser meter defaults.
pub const KEY_RING: Color32 = Color32::from_gray(100);
pub const WATERMARK: Color32 = Color32::from_gray(43);
pub const LINK: Color32 = Color32::from_rgb(170, 170, 255);
pub const METER_BORDER: Color32 = Color32::from_gray(128);
pub const METER_FILL: Color32 = Color32::from_rgb(119, 181, 119);
pub const BEAM: Color32 = accent_alpha(31);
pub const BEAM_EDGE: Color32 = accent_alpha(140);
pub const AREA: Color32 = accent_alpha(89);
pub const SCREEN: Color32 = accent_over(BG, 81);
pub const DIM: Color32 = Color32::from_black_alpha(140);
pub fn if_screen(on: bool) -> Color32 {
    if on {
        SCREEN
    } else {
        WATERMARK
    }
}

/// Soft white halo around the overview tablet, a little fainter than the pen's.
pub const GLOW: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
pub const TOGGLE_OUTLINE: Color32 = accent_over(Color32::from_gray(55), 19);
pub const TOGGLE_BEAM: Color32 = accent_over(BG, 10);
pub const TOGGLE_DOT: Color32 = Color32::from_gray(49);

pub const SCREEN_SIZE: Color32 = Color32::from_rgb(201, 209, 219);

/// Device CSS pixel dimensions, shared by pages and modal controls.
pub mod devices_layout {
    pub const PX_1_3: f32 = 1.3;
    pub const PX_594: f32 = 594.0;
    pub const PX_0_9: f32 = 0.9;
    pub const PX_0_5: f32 = 0.5;
    pub const PX_636: f32 = 636.0;
    pub const PX_552: f32 = 552.0;
    pub const PX_678: f32 = 678.0;
    pub const PX_679: f32 = 679.0;
    pub const PX_637: f32 = 637.0;
    pub const PX_595: f32 = 595.0;
    pub const PX_553: f32 = 553.0;
    pub const PX_448: f32 = 448.0;
    pub const PX_422: f32 = 422.0;
    pub const PX_369: f32 = 369.0;
    pub const PX_358: f32 = 358.0;
    pub const PX_301: f32 = 301.0;
    pub const PX_248: f32 = 248.0;
    pub const PX_206: f32 = 206.0;
    pub const PX_0_075: f32 = 0.075;
    pub const PX_431: f32 = 431.;
    pub const PX_425: f32 = 425.;
    pub const PX_738: f32 = 738.;
    pub const PX_61: f32 = 61.;
    pub const PX_46: f32 = 46.;
    pub const PX_41: f32 = 41.;
    pub const PX_394: f32 = 394.;
    pub const PX_37: f32 = 37.;
    pub const PX_364: f32 = 364.;
    pub const PX_318: f32 = 318.;
    pub const PX_308: f32 = 308.;
    pub const PX_285: f32 = 285.;
    pub const PX_202: f32 = 202.;
    pub const PX_1_9: f32 = 1.9;
    pub const PX_1_5: f32 = 1.5;
    pub const PX_1_45: f32 = 1.45;
    pub const PX_1_15: f32 = 1.15;
    pub const PX_19_6: f32 = 19.6;
    pub const PX_165: f32 = 165.;
    pub const PX_13: f32 = 13.;
    pub const PX_126: f32 = 126.;
    pub const PX_102: f32 = 102.;
    pub const PX_1: f32 = 1.;
    pub const PX_0_22: f32 = 0.22;
    pub const PX_0_088: f32 = 0.088;
    pub const PX_198: f32 = 198.;
    pub const PX_143: f32 = 143.;
    pub const PX_482: f32 = 482.;
    pub const PX_484: f32 = 484.;
    pub const PX_315: f32 = 315.;
    pub const KEY_WIDTH_VH: f32 = 0.52;
    pub const KEY_SPOTS: [f32; 4] = [0.19, 0.396, 0.602, 0.808];
    pub const KEY_Y: f32 = 0.12;
    pub const KEY_STEP: f32 = 0.045;
    pub const KEY_LABEL_Y: f32 = 0.19;
    pub const KEY_RING_HALF_WIDTH: f32 = 0.085;
    pub const KEY_RING_HALF_HEIGHT: f32 = 0.038;
    pub const KEY_RING_WIDTH: f32 = 0.17;
    pub const KEY_RING_HEIGHT: f32 = 0.1;
    pub const LINE_HEIGHT: f32 = 1.4;
    pub const TOGGLE_LINE_HEIGHT: f32 = 1.35;
    pub const TABLET_ACTIVE_X: f32 = 0.114;
    pub const TABLET_ACTIVE_Y: f32 = 0.304;
    pub const TABLET_ACTIVE_WIDTH: f32 = 0.79;
    pub const TABLET_ACTIVE_HEIGHT: f32 = 0.622;
    pub const PORTRAIT_SCALE: f32 = 0.79;
    pub const THIN_STROKE: f32 = 1.5;
    pub const PORTION_INSET: f64 = 0.1;
    pub const PORTION_SIZE: f64 = 0.8;
    pub const PORTION_MIN: f64 = 0.05;
    pub const TOGGLE_HEIGHT_VH: f32 = 0.34;

    pub const PX_515: f32 = 515.;
    pub const PX_197: f32 = 197.;
    pub const PX_456: f32 = 456.;
    pub const PX_332: f32 = 332.;
    pub const PX_53: f32 = 53.;
    pub const PX_2: f32 = 2.;
    pub const PX_3: f32 = 3.;
    pub const PX_3_5: f32 = 3.5;
    pub const PX_4: f32 = 4.;
    pub const PX_5: f32 = 5.;
    pub const PX_6: f32 = 6.;
    pub const PX_7: f32 = 7.;
    pub const PX_8: f32 = 8.;
    pub const PX_9: f32 = 9.;
    pub const PX_10: f32 = 10.;
    pub const PX_11: f32 = 11.;
    pub const PX_12: f32 = 12.;
    pub const PX_14: f32 = 14.;
    pub const PX_15: f32 = 15.;
    pub const PX_16: f32 = 16.;
    pub const PX_17: f32 = 17.;
    pub const PX_18: f32 = 18.;
    pub const PX_19: f32 = 19.;
    pub const PX_20: f32 = 20.;
    pub const PX_21: f32 = 21.;
    pub const PX_22: f32 = 22.;
    pub const PX_23: f32 = 23.;
    pub const PX_24: f32 = 24.;
    pub const PX_25: f32 = 25.;
    pub const PX_26: f32 = 26.;
    pub const PX_27: f32 = 27.;
    pub const PX_28: f32 = 28.;
    pub const PX_29: f32 = 29.;
    pub const PX_30: f32 = 30.;
    pub const PX_31: f32 = 31.;
    pub const PX_32: f32 = 32.;
    pub const PX_33: f32 = 33.;
    pub const PX_34: f32 = 34.;
    pub const PX_35: f32 = 35.;
    pub const PX_36: f32 = 36.;
    pub const PX_38: f32 = 38.;
    pub const PX_39: f32 = 39.;
    pub const PX_40: f32 = 40.;
    pub const PX_44: f32 = 44.;
    pub const PX_45: f32 = 45.;
    pub const PX_48: f32 = 48.;
    pub const PX_50: f32 = 50.;
    pub const PX_52: f32 = 52.;
    pub const PX_54: f32 = 54.;
    pub const PX_55: f32 = 55.;
    pub const PX_56: f32 = 56.;
    pub const PX_57: f32 = 57.;
    pub const PX_59: f32 = 59.;
    pub const PX_60: f32 = 60.;
    pub const PX_63: f32 = 63.;
    pub const PX_64: f32 = 64.;
    pub const PX_65: f32 = 65.;
    pub const PX_68: f32 = 68.;
    pub const PX_69: f32 = 69.;
    pub const PX_70: f32 = 70.;
    pub const PX_71: f32 = 71.;
    pub const PX_72: f32 = 72.;
    pub const PX_73: f32 = 73.;
    pub const PX_75: f32 = 75.;
    pub const PX_79_5: f32 = 79.5;
    pub const PX_80: f32 = 80.;
    pub const PX_85: f32 = 85.;
    pub const PX_88: f32 = 88.;
    pub const PX_90: f32 = 90.;
    pub const PX_92_5: f32 = 92.5;
    pub const PX_92: f32 = 92.;
    pub const PX_93_5: f32 = 93.5;
    pub const PX_95: f32 = 95.;
    pub const PX_96: f32 = 96.;
    pub const PX_100: f32 = 100.;
    pub const PX_110: f32 = 110.;
    pub const PX_113: f32 = 113.;
    pub const PX_116: f32 = 116.;
    pub const PX_117: f32 = 117.;
    pub const PX_118: f32 = 118.;
    pub const PX_120: f32 = 120.;
    pub const PX_122: f32 = 122.;
    pub const PX_123: f32 = 123.;
    pub const PX_124: f32 = 124.;
    pub const PX_125: f32 = 125.;
    pub const PX_129: f32 = 129.;
    pub const PX_130: f32 = 130.;
    pub const PX_132: f32 = 132.;
    pub const PX_133: f32 = 133.;
    pub const PX_134: f32 = 134.;
    pub const PX_138: f32 = 138.;
    pub const PX_140: f32 = 140.;
    pub const PX_145: f32 = 145.;
    pub const PX_147: f32 = 147.;
    pub const PX_150: f32 = 150.;
    pub const PX_151: f32 = 151.;
    pub const PX_154: f32 = 154.;
    pub const PX_156: f32 = 156.;
    pub const PX_158: f32 = 158.;
    pub const PX_159: f32 = 159.;
    pub const PX_160: f32 = 160.;
    pub const PX_165_5: f32 = 165.5;
    pub const PX_166: f32 = 166.;
    pub const PX_167: f32 = 167.;
    pub const PX_168: f32 = 168.;
    pub const PX_170: f32 = 170.;
    pub const PX_171: f32 = 171.;
    pub const PX_174: f32 = 174.;
    pub const PX_175: f32 = 175.;
    pub const PX_176: f32 = 176.;
    pub const PX_178: f32 = 178.;
    pub const PX_180: f32 = 180.;
    pub const PX_187: f32 = 187.;
    pub const PX_190: f32 = 190.;
    pub const PX_196: f32 = 196.;
    pub const PX_200: f32 = 200.;
    pub const PX_201: f32 = 201.;
    pub const PX_205: f32 = 205.;
    pub const PX_207: f32 = 207.;
    pub const PX_208: f32 = 208.;
    pub const PX_209: f32 = 209.;
    pub const PX_210: f32 = 210.;
    pub const PX_211: f32 = 211.;
    pub const PX_214: f32 = 214.;
    pub const PX_215: f32 = 215.;
    pub const PX_217: f32 = 217.;
    pub const PX_218: f32 = 218.;
    pub const PX_220: f32 = 220.;
    pub const PX_221: f32 = 221.;
    pub const PX_222: f32 = 222.;
    pub const PX_225: f32 = 225.;
    pub const PX_229: f32 = 229.;
    pub const PX_230: f32 = 230.;
    pub const PX_231: f32 = 231.;
    pub const PX_234: f32 = 234.;
    pub const PX_235: f32 = 235.;
    pub const PX_236: f32 = 236.;
    pub const PX_240: f32 = 240.;
    pub const PX_241: f32 = 241.;
    pub const PX_242: f32 = 242.;
    pub const PX_243: f32 = 243.;
    pub const PX_245: f32 = 245.;
    pub const PX_251: f32 = 251.;
    pub const PX_257: f32 = 257.;
    pub const PX_258: f32 = 258.;
    pub const PX_260: f32 = 260.;
    pub const PX_263: f32 = 263.;
    pub const PX_265: f32 = 265.;
    pub const PX_270: f32 = 270.;
    pub const PX_275: f32 = 275.;
    pub const PX_277: f32 = 277.;
    pub const PX_280: f32 = 280.;
    pub const PX_288: f32 = 288.;
    pub const PX_289: f32 = 289.;
    pub const PX_290: f32 = 290.;
    pub const PX_300: f32 = 300.;
    pub const PX_323: f32 = 323.;
    pub const PX_327: f32 = 327.;
    pub const PX_329: f32 = 329.;
    pub const PX_330: f32 = 330.;
    pub const PX_340: f32 = 340.;
    pub const PX_348: f32 = 348.;
    pub const PX_356: f32 = 356.;
    pub const PX_360: f32 = 360.;
    pub const PX_363: f32 = 363.;
    pub const PX_370: f32 = 370.;
    pub const PX_372: f32 = 372.;
    pub const PX_380: f32 = 380.;
    pub const PX_384: f32 = 384.;
    pub const PX_387: f32 = 387.;
    pub const PX_400: f32 = 400.;
    pub const PX_405: f32 = 405.;
    pub const PX_409: f32 = 409.;
    pub const PX_428: f32 = 428.;
    pub const PX_430: f32 = 430.;
    pub const PX_432: f32 = 432.;
    pub const PX_436: f32 = 436.;
    pub const PX_440: f32 = 440.;
    pub const PX_471: f32 = 471.;
    pub const PX_472: f32 = 472.;
    pub const PX_473: f32 = 473.;
    pub const PX_478: f32 = 478.;
    pub const PX_480: f32 = 480.;
    pub const PX_485: f32 = 485.;
    pub const PX_487: f32 = 487.;
    pub const PX_490: f32 = 490.;
    pub const PX_492: f32 = 492.;
    pub const PX_500: f32 = 500.;
    pub const PX_502: f32 = 502.;
    pub const PX_520: f32 = 520.;
    pub const PX_540: f32 = 540.;
    pub const PX_560: f32 = 560.;
    pub const PX_568: f32 = 568.;
    pub const PX_600: f32 = 600.;
    pub const PX_650: f32 = 650.;
    pub const PX_669: f32 = 669.;
    pub const PX_670: f32 = 670.;
    pub const PX_769: f32 = 769.;
    pub const PX_845: f32 = 845.;
    pub const PX_892: f32 = 892.;
}
pub const DISABLED_ACCENT: Color32 = accent_over(PANEL, 128);

pub const TOGGLE_BEAM_ACTIVE: Color32 = accent_alpha(46);

pub const FULL_RADIUS: u8 = 255;

pub const UNUSED_AREA: Color32 = Color32::from_black_alpha(89);

pub const DIALOG_SHADOW: Color32 = Color32::from_black_alpha(128);

/// On-screen shortcut dimensions copied from style.css.
pub mod shortcuts_layout {
    pub const COMPACT_NAV_HEIGHT: f32 = 580.;
    pub const ACTION_GROUP_HEIGHT: f32 = 38.4;
    use egui::Color32;
    pub const RADIAL_SIZES: [f32; 5] = [240., 290., 340., 390., 440.];
    pub const CELL_SIZES: [f32; 5] = [60., 70., 80., 92., 104.];
    pub const TEXT_SIZES: [f32; 5] = [11., 12., 13., 15., 17.];
    pub const GESTURE: Color32 = Color32::from_gray(110);
    pub const HOVER: Color32 = Color32::from_gray(68);
    pub const WATERMARK: Color32 = Color32::from_gray(43);
    pub const SHADOW: Color32 = Color32::from_black_alpha(115);
    pub const PREVIEW_WIDTH: f32 = 460.;
    pub const OPTIONS_WIDTH: f32 = 240.;
    pub const GAP: f32 = 50.;
    pub const TOP: f32 = 148.;
    pub const MENU_TOP: f32 = 215.;
    pub const OPTIONS_TOP: f32 = 245.;
    pub const SLIDER_STEP: f32 = 118.;
    pub const TOGGLE_TOP: f32 = 483.;
    /// Selected entry's name field, below the toggle.
    pub const NAME_TOP: f32 = 541.;
    pub const SPLIT_MIN: f32 = 690.;
    pub const MAX_WIDTH: f32 = 1040.;
    pub const PREVIEW_MAX: f32 = 380.;
    pub const PREVIEW_SHARE: f32 = 0.38;
    pub const CARD_RADIUS: u8 = 14;
    pub const CARD_GAP: f32 = 24.;
    pub const INSET: f32 = 20.;
    pub const TITLE_HEIGHT: f32 = 76.;
    pub const INTRO_HEIGHT: f32 = 344.;
    pub const COMPACT_HEIGHT: f32 = 204.;
    pub const ART_SIZE: f32 = 208.;
    pub const GRID_STEP: f32 = 22.;
    pub const POINTS_PER_MM: f32 = 96. / 25.4;
    pub const DEMO_PERIOD: f32 = 2.;
    pub const SAVED_SECONDS: f32 = 1.6;
    pub const COMPACT_ART: f32 = 104.;
    pub const SPEED_HEIGHT: f32 = 206.;
    pub const PRECISION_HEIGHT: f32 = 254.;
    pub const SIMPLE_HEIGHT: f32 = 132.;
    pub const MENU_MIN: f32 = 304.;
    pub const MENU_OPTIONS: f32 = 292.;
    pub const MENU_EDITOR: f32 = 94.;
    pub const MENU_HINT: f32 = 104.;
    pub const MENU_TOGGLE: f32 = 220.;
    pub const MENU_NAME: f32 = 274.;
    pub const ROW_TOP: f32 = 56.;
    pub const ROW_STEP: f32 = 48.;
    pub const SLIDER_STEP_PAN: f32 = 100.;
    pub const RESET_HEIGHT: f32 = 60.;
    pub const GROUP_SPACE: f32 = 16.;
    pub const LINE_HEIGHT: f32 = 21.75;
    pub const CELL_GAP: f32 = 6.;
    pub const GRID_PAD: f32 = 13.;
    pub const GRID_HEADER: f32 = 47.;
    pub const GRID_BOTTOM: f32 = 13.;
    pub const EDGE: f32 = 8.;
}

/// Radial shortcut geometry at a 300-point diameter.
pub mod radial {
    use egui::{Color32, Vec2};

    pub const DIAMETER: f32 = 300.;
    pub const ORBIT: f32 = 105.;
    pub const BUTTON_RADIUS: f32 = 28.;
    pub const ACTIVE_RADIUS: f32 = 36.;
    pub const HUB_RADIUS: f32 = 18.;
    pub const ICON: f32 = 22.;
    pub const ACTIVE_ICON: f32 = 26.;
    pub const HUB_ICON: f32 = 16.;
    pub const BUTTON: Color32 = Color32::from_rgba_unmultiplied_const(58, 58, 58, 224);
    pub const BUTTON_BORDER: Color32 = super::interaction::WHITE_6;
    pub const BUTTON_BORDER_WIDTH: f32 = 1.;
    pub const SHADOW: Color32 = Color32::from_black_alpha(92);
    pub const SHADOW_OFFSET: f32 = 2.;
    pub const SHADOW_BLUR: f32 = 7.;
    pub const HUB: Color32 = Color32::from_rgba_unmultiplied_const(90, 90, 90, 217);
    pub const HUB_ICON_COLOR: Color32 = Color32::from_gray(216);
    pub const DISABLED_ICON: Color32 = Color32::from_rgba_premultiplied(77, 77, 77, 77);
    pub const RING_GAP: f32 = 2.;
    pub const RING_WIDTH: f32 = 2.;
    pub const HALO: Color32 = super::accent_alpha(112);
    pub const HALO_BLUR: f32 = 10.;
    pub const GRADIENT_SEGMENTS: u32 = 64;
    pub const BEAM_AT_HUB: Color32 = super::accent_alpha(140);
    pub const BEAM_AT_BUTTON: Color32 = super::accent_alpha(38);
    pub const BEAM_HUB_WIDTH: f32 = 10.;
    pub const BEAM_BUTTON_WIDTH_RATIO: f32 = 0.7;
    pub const LABEL_FILL: Color32 = Color32::WHITE;
    pub const LABEL_TEXT: Color32 = Color32::from_gray(26);
    pub const LABEL_FONT: f32 = 14.;
    pub const LABEL_DEFAULT_TEXT_SIZE: f32 = super::shortcuts_layout::TEXT_SIZES[2];
    pub const LABEL_RADIUS: f32 = 8.;
    pub const LABEL_PADDING: Vec2 = egui::vec2(12., 6.);
    pub const LABEL_ARROW_WIDTH: f32 = 10.;
    pub const LABEL_ARROW_HEIGHT: f32 = 6.;
    pub const LABEL_ARROW_OVERLAP: f32 = 2.;
    pub const LABEL_GAP: f32 = 8.;
    pub const LABEL_SHADOW: Color32 = Color32::from_black_alpha(77);
    pub const LABEL_SHADOW_OFFSET: f32 = 2.;
    pub const LABEL_SHADOW_BLUR: f32 = 8.;
    pub const HOVER_TIME: f32 = 0.12;

    // Preserve the angular sectors and their inner and outer reach.
    pub const HIT_INNER_RATIO: f32 = 34. / 204.;
    pub const HIT_OUTER_RATIO: f32 = 100. / 204.;
}

// Mode change card and motion, mirrored by the GNOME Shell extension.
pub mod mode_osd {
    use egui::{Color32, Vec2};

    pub const SIZE: Vec2 = egui::vec2(320., 150.);
    pub const RADIUS: u8 = 28;
    pub const FILL: Color32 = Color32::from_rgba_unmultiplied_const(30, 30, 30, 219);
    pub const BORDER: Color32 = super::radial::BUTTON_BORDER;
    pub const BORDER_WIDTH: f32 = super::radial::BUTTON_BORDER_WIDTH;
    pub const BUTTON_RADIUS: f32 = 32.;
    pub const BUTTON_OFFSET: f32 = 64.;
    pub const ICON_CENTER_Y: f32 = 58.;
    pub const PREVIOUS_ICON: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 128);
    pub const ARROW_SIZE: f32 = 26.;
    pub const ARROW_TRAVEL: f32 = 12.;
    pub const LABEL_CENTER_Y: f32 = 121.;
    pub const FONT: f32 = 15.;
    pub const SHOW_TIME: f32 = 0.25;
    pub const POP_TIME: f32 = 0.8;
    pub const HOLD_TIME: f32 = 1.65;
    pub const HIDE_TIME: f32 = 0.3;
    pub const FADE_AT: f32 = SHOW_TIME + POP_TIME + HOLD_TIME;
    pub const LIFETIME: f32 = FADE_AT + HIDE_TIME;
    pub const START_SCALE: f32 = super::interaction::OVERLAY_SCALE_START;
    pub const POP_SCALE: f32 = 0.08;
}

// Settings CSS status and modal tokens.
pub mod settings_layout {
    use egui::Color32;
    pub const BACKUP_TITLE_WIDTH: f32 = 208.;
    pub const BACKUP_LINE_HEIGHT: f32 = 21.;
    pub const HINT_WIDTH: f32 = 720.;
    pub const CONTENT_TOP: f32 = 187.;
    /// Single page: a heading over each section card, stacked down the page.
    pub const SECTION_TOP: f32 = 138.;
    pub const SECTION_FONT: f32 = 20.;
    pub const SECTION_CARD: f32 = 38.;
    pub const SECTION_GAP: f32 = 34.;
    pub const BOTTOM_MARGIN: f32 = 24.;
    pub const GENERAL_HEIGHT: f32 = 386.;
    pub const SERVICE_BUTTON: f32 = 219.;
    pub const SERVICE_RULE: f32 = 293.;
    pub const LANGUAGE_Y: f32 = 322.;
    pub const LANGUAGE_RULE: f32 = 375.;
    pub const SEARCH_LIMIT: usize = 80;
    pub const DEVICE_HEIGHT: f32 = 158.;
    pub const NO_DEVICE_HEIGHT: f32 = 62.;
    pub const BACKUP_HEIGHT: f32 = 190.;
    /// Backups card without the empty-table row, before the rows' heights.
    pub const BACKUP_ROWS_HEIGHT: f32 = 146.;
    /// General rows below the language field.
    pub const AUTOSTART_Y: f32 = 395.;
    pub const AUTOSTART_RULE: f32 = 445.;
    pub const SHELL_Y: f32 = 465.;
    pub const HINT_Y: f32 = 504.;
    pub const BLUR_HEIGHT: f32 = 120.;
    pub const BLUR_RULE: f32 = CONTENT_TOP + BLUR_HEIGHT;
    pub const BLUR_Y: f32 = 206.;
    pub const BLUR_HINT_Y: f32 = 244.;
    pub const BLUR_UNSUPPORTED_Y: f32 = 272.;
    /// Update row below the blur row, same rhythm.
    pub const UPDATE_HEIGHT: f32 = 148.;
    pub const UPDATE_Y: f32 = BLUR_Y;
    pub const UPDATE_HINT_Y: f32 = BLUR_HINT_Y;
    pub const UPDATE_BUTTON_Y: f32 = 270.;
    pub const UPDATE_RULE: f32 = CONTENT_TOP + UPDATE_HEIGHT;
    pub const DISABLED_THUMB: Color32 = super::MUTED;
    pub const CJK_OFFSET: f32 = -2.;
    pub const INPUT_BORDER: Color32 = Color32::from_gray(118);
    pub const INPUT: Color32 = Color32::from_gray(59);
    pub const FOCUS: Color32 = super::accent_alpha(77);
    pub const ACTIVE: Color32 = Color32::from_gray(68);
    pub const RUNNING: Color32 = Color32::from_rgb(48, 164, 108);
    pub const STOPPED: Color32 = Color32::from_rgb(229, 72, 77);
    pub const DIALOG_SHADOW: Color32 = Color32::from_black_alpha(128);
    pub const SELECT_SHADOW: Color32 = Color32::from_black_alpha(115);
    pub const TOAST_SHADOW: Color32 = Color32::from_black_alpha(102);
    pub const BACKDROP: Color32 = Color32::from_black_alpha(115);
    pub const SWITCH_RADIUS: u8 = 15;
    pub const MENU_RADIUS: u8 = 10;
    pub const DIALOG_SHADOW_Y: i8 = 20;
    pub const DIALOG_SHADOW_BLUR: u8 = 50;
    pub const SELECT_SHADOW_Y: i8 = 10;
    pub const SELECT_SHADOW_BLUR: u8 = 30;
    pub const TOAST_SHADOW_Y: i8 = 6;
    pub const TOAST_SHADOW_BLUR: u8 = 20;
    pub const TOAST_MS: u64 = 3500;
    pub const PX_0: f32 = 0.;
    pub const PX_0_04: f32 = 0.04;
    pub const PX_0_1: f32 = 0.1;
    pub const PX_0_13: f32 = 0.13;
    pub const PX_0_16: f32 = 0.16;
    pub const PX_0_18: f32 = 0.18;
    pub const PX_0_23: f32 = 0.23;
    pub const PX_0_68: f32 = 0.68;
    pub const PX_1: f32 = 1.;
    pub const PX_1_45: f32 = 1.45;
    pub const PX_1_5: f32 = 1.5;
    pub const PX_1_6: f32 = 1.6;
    pub const PX_2: f32 = 2.;
    pub const PX_3: f32 = 3.;
    pub const PX_4: f32 = 4.;
    pub const PX_4_5: f32 = 4.5;
    pub const PX_5: f32 = 5.;
    pub const PX_6: f32 = 6.;
    pub const PX_7: f32 = 7.;
    pub const PX_8: f32 = 8.;
    pub const PX_9: f32 = 9.;
    pub const PX_10: f32 = 10.;
    pub const PX_12: f32 = 12.;
    pub const PX_13: f32 = 13.;
    pub const PX_14: f32 = 14.;
    pub const PX_15: f32 = 15.;
    pub const PX_16: f32 = 16.;
    pub const PX_17_55: f32 = 17.55;
    pub const PX_18: f32 = 18.;
    pub const PX_19: f32 = 19.;
    pub const PX_20: f32 = 20.;
    pub const PX_22: f32 = 22.;
    pub const PX_24: f32 = 24.;
    pub const PX_24_57: f32 = 24.57;
    pub const PX_29: f32 = 29.;
    pub const PX_30: f32 = 30.;
    pub const PX_32: f32 = 32.;
    pub const PX_33: f32 = 33.;
    pub const PX_33_6: f32 = 33.6;
    pub const PX_35: f32 = 35.;
    pub const PX_36: f32 = 36.;
    pub const PX_38: f32 = 38.;
    pub const PX_39: f32 = 39.;
    pub const PX_40: f32 = 40.;
    pub const PX_48: f32 = 48.;
    pub const PX_49: f32 = 49.;
    pub const PX_52: f32 = 52.;
    pub const PX_52_5: f32 = 52.5;
    pub const PX_55: f32 = 55.;
    pub const PX_56: f32 = 56.;
    pub const PX_58: f32 = 58.;
    pub const PX_61: f32 = 61.;
    pub const PX_63: f32 = 63.;
    pub const PX_65: f32 = 65.;
    pub const PX_77: f32 = 77.;
    pub const PX_82: f32 = 82.;
    pub const PX_88: f32 = 88.;
    pub const PX_95: f32 = 95.;
    pub const PX_96: f32 = 96.;
    pub const PX_100: f32 = 100.;
    pub const PX_138: f32 = 138.;
    pub const PX_141: f32 = 141.;
    pub const PX_146: f32 = 146.;
    pub const PX_160: f32 = 160.;
    pub const PX_180: f32 = 180.;
    pub const PX_181: f32 = 181.;
    pub const PX_187: f32 = 187.;
    pub const PX_190: f32 = 190.;
    pub const PX_200: f32 = 200.;
    pub const PX_204: f32 = 204.;
    pub const PX_206: f32 = 206.;
    pub const PX_210: f32 = 210.;
    pub const PX_225: f32 = 225.;
    pub const PX_230: f32 = 230.;
    pub const PX_235: f32 = 235.;
    pub const PX_244: f32 = 244.;
    pub const PX_246: f32 = 246.;
    pub const PX_254_5: f32 = 254.5;
    pub const PX_272: f32 = 272.;
    pub const PX_274: f32 = 274.;
    pub const PX_295_5: f32 = 295.5;
    pub const PX_306_5: f32 = 306.5;
    pub const PX_320: f32 = 320.;
    pub const PX_321: f32 = 321.;
    pub const PX_326: f32 = 326.;
    pub const PX_332: f32 = 332.;
    pub const PX_352_5: f32 = 352.5;
    pub const PX_360: f32 = 360.;
    pub const PX_380: f32 = 380.;
    pub const PX_389_5: f32 = 389.5;
    pub const PX_422: f32 = 422.;
    pub const PX_460: f32 = 460.;
    pub const PX_525_5: f32 = 525.5;
    pub const PX_558: f32 = 558.;
    pub const PX_560: f32 = 560.;
    pub const PX_595: f32 = 595.;
    pub const PX_661_5: f32 = 661.5;
    pub const PX_678: f32 = 678.;
    pub const PX_692: f32 = 692.;
    pub const PX_745: f32 = 745.;
    pub const PX_752_5: f32 = 752.5;
    pub const PX_783: f32 = 783.;
    pub const PX_808: f32 = 808.;
    pub const PX_822: f32 = 822.;
    pub const PX_842: f32 = 842.;
}

/// ExpressKey spots on the Intuos S artwork, as fractions of the image.
pub mod device_art {
    pub const INTUOS_S_WL_RATIO: f32 = 1143. / 1427.;
    pub const INTUOS_M_RATIO: f32 = 1142. / 1447.;
    pub const INTUOS_M_WL_RATIO: f32 = 1072. / 1414.;
    pub const ONE_RATIO: f32 = 1142. / 1500.;
    pub const ONE_12_RATIO: f32 = 948. / 1396.;
    pub const ONE_13_RATIO: f32 = 1108. / 1578.;
    pub const PRO_S_RATIO: f32 = 931. / 1479.;
    pub const PRO_M_RATIO: f32 = 948. / 1464.;
    pub const PRO_L_RATIO: f32 = 979. / 1470.;
    pub const INTUOS_S_RATIO: f32 = 1107. / 1387.;
    pub const INTUOS_M_KEY_X: [f32; 4] = [0.255, 0.414, 0.572, 0.731];
    pub const INTUOS_M_KEY_Y: f32 = 0.12;
    pub const INTUOS_M_WL_KEY_X: [f32; 4] = [0.255, 0.414, 0.572, 0.731];
    pub const INTUOS_M_WL_KEY_Y: f32 = 0.115;
    pub const PRO_S_RING: (f32, f32) = (0.098, 0.50);
    pub const PRO_M_RING: (f32, f32) = (119.5 / 1464., 475. / 948.);
    pub const PRO_L_RING: (f32, f32) = (0.063, 0.455);
    pub const RING_HIT_RATIO: f32 = 0.06;
    pub const INTUOS_M_ACTIVE: [f32; 4] = [0.10, 0.25, 0.80, 0.63];
    pub const ONE_ACTIVE: [f32; 4] = [0.09, 0.26, 0.82, 0.61];
    pub const ONE_12_ACTIVE: [f32; 4] = [0.08, 0.14, 0.85, 0.75];
    pub const ONE_13_ACTIVE: [f32; 4] = [0.08, 0.14, 0.86, 0.74];
    pub const PRO_S_ACTIVE: [f32; 4] = [0.20, 0.20, 0.58, 0.59];
    pub const PRO_M_ACTIVE: [f32; 4] = [0.155, 0.17, 0.65, 0.62];
    pub const PRO_L_ACTIVE: [f32; 4] = [0.13, 0.125, 0.72, 0.73];
    pub const PRO_S_KEYS_RATIO: f32 = 770. / 290.;
    pub const PRO_M_KEYS_RATIO: f32 = 720. / 239.;
    pub const PRO_L_KEYS_RATIO: f32 = 555. / 185.;
    pub const PRO_S_PANEL_RING: (f32, f32) = (PRO_S_KEY_X, (PRO_S_RING.1 * 931. - 100.) / 770.);
    pub const PRO_M_PANEL_RING: (f32, f32) = (PRO_M_KEY_X, (PRO_M_RING.1 * 948. - 100.) / 720.);
    pub const PRO_L_PANEL_RING: (f32, f32) = (PRO_L_KEY_X, (PRO_L_RING.1 * 979. - 175.) / 555.);
    pub const PRO_S_KEY_X: f32 = 0.098 * 1479. / 290.;
    pub const PRO_S_KEY_Y: [f32; 6] = [0.064, 0.154, 0.245, 0.729, 0.825, 0.922];
    pub const PRO_M_KEY_X: f32 = 0.5;
    pub const PRO_M_KEY_Y: [f32; 8] = [0.073, 0.151, 0.227, 0.305, 0.705, 0.783, 0.861, 0.938];
    pub const PRO_L_KEY_X: f32 = 0.063 * 1470. / 185.;
    pub const PRO_L_KEY_Y: [f32; 8] = [0.055, 0.135, 0.214, 0.293, 0.690, 0.769, 0.849, 0.928];

    pub const INTUOS_KEY_X: [f32; 4] = [0.189, 0.395, 0.602, 0.808];
    pub const INTUOS_KEY_Y: f32 = 0.15;
    /// Intuos 2015 (CTL/CTH-490, 690): a pill of two keys in each top
    /// corner, ordered A-D as libwacom: outer left, inner left, outer
    /// right, inner right.
    pub const INTUOS_2015_S_RATIO: f32 = 1282. / 1453.;
    pub const INTUOS_2015_M_RATIO: f32 = 1169. / 1376.;
    pub const INTUOS_2015_S_KEYS: [(f32, f32); 4] = [
        (0.069, 0.160),
        (0.124, 0.226),
        (0.929, 0.160),
        (0.875, 0.226),
    ];
    pub const INTUOS_2015_M_KEYS: [(f32, f32); 4] = [
        (0.051, 0.127),
        (0.091, 0.181),
        (0.952, 0.127),
        (0.908, 0.181),
    ];
    pub const INTUOS_2015_S_ACTIVE: [f32; 4] = [0.135, 0.380, 0.730, 0.519];
    pub const INTUOS_2015_M_ACTIVE: [f32; 4] = [0.105, 0.321, 0.790, 0.583];
    /// Intuos Pro 2013 ExpressKeys panels (S: 6 keys, M/L: 8), keys centred.
    pub const PRO_2013_KEY_X: f32 = 0.5;
    pub const PRO_2013_S_KEY_Y: [f32; 6] = [0.096, 0.183, 0.267, 0.731, 0.815, 0.9];
    pub const PRO_2013_ML_KEY_Y: [f32; 8] =
        [0.081, 0.156, 0.229, 0.302, 0.696, 0.769, 0.842, 0.915];
    /// Touch ring mode LEDs (fractions of the panel art), modes 1-4 clockwise from top left.
    pub const PRO_2013_S_RING_SPOTS: [(f32, f32); 4] = [
        (0.206, 0.378),
        (0.794, 0.378),
        (0.794, 0.622),
        (0.206, 0.622),
    ];
    pub const PRO_2013_ML_RING_SPOTS: [(f32, f32); 4] = [
        (0.204, 0.394),
        (0.796, 0.394),
        (0.796, 0.606),
        (0.204, 0.606),
    ];
    /// Height / width of the panel artwork.
    pub const PRO_2013_S_RATIO: f32 = 520. / 218.;
    pub const PRO_2013_ML_RATIO: f32 = 520. / 186.;
    /// Height / width of the whole-tablet thumbnail.
    pub const PRO_2013_ACTIVE_X: f32 = 328. / 1696.;
    pub const PRO_2013_ACTIVE_Y: f32 = 248. / 1124.;
    pub const PRO_2013_ACTIVE_WIDTH: f32 = 996. / 1696.;
    pub const PRO_2013_ACTIVE_HEIGHT: f32 = 624. / 1124.;
    pub const PRO_2013_ACTIVE_CENTER_X: f32 = PRO_2013_ACTIVE_X + PRO_2013_ACTIVE_WIDTH / 2.;
    pub const PRO_2013_TABLET_RATIO: f32 = 281. / 424.;
}

/// Interaction values copied from style.css, select.css and frame.css.
/// Application strip: app pills, the Add pill, hover remove and scroll arrows.
/// Overview hero: connection status beside the model, then the info button.
pub mod overview_layout {
    pub const STATUS_GAP: f32 = 16.;
    pub const STATUS_ICON: f32 = 16.;
    pub const STATUS_TEXT_GAP: f32 = 6.;
    pub const BUTTON_TOP: f32 = 246.;
    pub const BUTTON_HEIGHT: f32 = 34.;
    pub const BUTTON_PAD: f32 = 10.;
    pub const BUTTON_ICON: f32 = 16.;
    pub const BUTTON_GAP: f32 = 8.;
    pub const CHEVRON: f32 = 14.;
}
/// Overview shortcut pills over the tablet and pen art: dark glass with an
/// accent icon badge and a chevron.
pub mod overview_chip {
    use egui::Color32 as C;
    pub const HEIGHT: f32 = 34.;
    pub const RADIUS: u8 = 17;
    pub const STEP: f32 = 42.;
    pub const MIN_WIDTH: f32 = 170.;
    pub const PAD_LEFT: f32 = 5.;
    pub const PAD_RIGHT: f32 = 12.;
    pub const BADGE: f32 = 24.;
    pub const ICON: f32 = 14.;
    pub const GAP: f32 = 9.;
    pub const CHEVRON_GAP: f32 = 10.;
    pub const CHEVRON: f32 = 12.;
    pub const FONT: f32 = 14.;
    pub const FILL: C = C::from_rgba_unmultiplied_const(26, 26, 28, 205);
    pub const FILL_HOVER: C = C::from_rgba_unmultiplied_const(40, 40, 44, 225);
    pub const BORDER: C = C::from_rgba_unmultiplied_const(255, 255, 255, 30);
    pub const BORDER_HOVER: C = super::accent_alpha(160);
    pub const BADGE_FILL: C = super::accent_alpha(56);
    pub const BADGE_FILL_HOVER: C = super::ACCENT;
    pub const SHADOW: C = C::from_black_alpha(110);
    pub const SHADOW_Y: i8 = 4;
    pub const SHADOW_BLUR: u8 = 14;
}
/// About this device: details and live pen input cards.
pub mod about_layout {
    pub const LEFT: f32 = 289.;
    pub const TOP: f32 = 236.;
    pub const MAX_WIDTH: f32 = 600.;
    pub const MIN_COLUMN: f32 = 340.;
    pub const MAX_COLUMN: f32 = 440.;
    pub const GAP: f32 = 16.;
    pub const PAD: f32 = 20.;
    pub const ICON: f32 = 16.;
    pub const TITLE_LEFT: f32 = 26.;
    pub const TITLE: f32 = 16.;
    pub const NAME_TOP: f32 = 54.;
    pub const KIND_TOP: f32 = 76.;
    pub const DIVIDER_TOP: f32 = 106.;
    pub const ROWS_TOP: f32 = 122.;
    pub const ROW_STEP: f32 = 30.;
    pub const LABEL: f32 = 14.;
    pub const VALUE: f32 = 15.;
    pub const VALUE_COL: f32 = 170.;
    pub const PILL_HEIGHT: f32 = 26.;
    pub const PILL_PAD: f32 = 12.;
    pub const DOT: f32 = 3.;
    pub const METERS_TOP: f32 = 56.;
    pub const METER_STEP: f32 = 54.;
    pub const BAR_TOP: f32 = 24.;
    pub const BAR: f32 = 6.;
}
/// Display toggle help dialog, showing the old Display toggle page.
pub mod toggle_dialog {
    pub const WIDTH: f32 = 600.;
    pub const HEIGHT: f32 = 520.;
    pub const ART_SCALE: f32 = 0.85;
    pub const ART_TOP: f32 = 64.;
    pub const CLOSE: f32 = 28.;
    /// Help mark drawn at the right of the Display toggle action row.
    pub const MARK_RIGHT: f32 = 20.;
}
/// Open/Run dialog: command field over the installed-apps list.
pub mod run_dialog {
    pub const WIDTH: f32 = 460.;
    pub const HEIGHT: f32 = 500.;
    pub const PAD: f32 = 24.;
    pub const TITLE: f32 = 18.;
    pub const LABEL: f32 = 13.;
    pub const FIELD_LABEL_TOP: f32 = 44.;
    pub const FIELD_TOP: f32 = 64.;
    pub const FIELD_HEIGHT: f32 = 40.;
    pub const LIST_LABEL_TOP: f32 = 122.;
    pub const LIST_TOP: f32 = 142.;
    /// Space between the list and the buttons row.
    pub const LIST_BOTTOM: f32 = 76.;
    pub const ROW_HEIGHT: f32 = 44.;
    pub const ICON: f32 = 28.;
    pub const ICON_LEFT: f32 = 10.;
    pub const NAME_LEFT: f32 = 48.;
    pub const LIST_INSET: f32 = 4.;
}
pub mod app_strip {
    /// Pushes the strip down so its top gap matches the content padding (28).
    pub const TOP_SHIFT: f32 = 6.0;
    /// Width of a scroll arrow button.
    pub const ARROW: f32 = 28.;
    pub const ARROW_ICON: f32 = 16.;
    pub const GAP: f32 = 6.;
    /// Room between the last control and the card's right edge.
    pub const PAD: f32 = 12.;
    /// Extra pill width an app reserves for its remove button.
    pub const CLOSE_ROOM: f32 = 30.;
    pub const CLOSE: f32 = 18.;
    pub const CLOSE_ICON: f32 = 12.;
    /// Remove button center, from the pill's right edge.
    pub const CLOSE_INSET: f32 = 17.;
    pub const ADD_PAD_LEFT: f32 = 12.;
    pub const ADD_ICON: f32 = 16.;
    pub const ADD_GAP: f32 = 8.;
    pub const ADD_PAD_RIGHT: f32 = 16.;
    pub const ADD_TEXT_Y: f32 = 9.;
    /// Active-profile badge on a pill's top right corner.
    pub const BADGE: f32 = 4.;
    pub const BADGE_RING: f32 = 2.;
    pub const BADGE_X: f32 = 12.;
    pub const BADGE_Y: f32 = 4.;
    /// App icon at the start of a pill.
    pub const PILL_ICON: f32 = 20.;
    /// Arrow click scroll distance.
    pub const STEP: f32 = 220.;
    pub const SCROLL_TIME: f32 = 0.18;
}

/// The shared scroll thumb (no track), the same on every scrolling surface.
pub mod scroll {
    use egui::Color32;
    pub const WIDTH: f32 = 4.0;
    pub const INSET: f32 = 4.0;
    pub const MIN_THUMB: f32 = 24.0;
    /// Extra grab width on each side of the thin thumb.
    pub const HIT_PAD: f32 = 4.0;
    pub const RADIUS: u8 = 2;
    pub const THUMB: Color32 = super::FAINT;
    pub const ACTIVE: Color32 = super::MUTED;
}

pub mod interaction {
    use egui::Color32 as C;
    pub const RAISED_HOVER: C = C::from_gray(68);
    pub const WHITE_6: C = C::from_rgba_premultiplied(15, 15, 15, 15);
    pub const WHITE_8: C = C::from_rgba_premultiplied(20, 20, 20, 20);
    /// ACCENT at 12% and 18%, for selected pen callouts.
    pub const ACCENT_TINT: C = super::accent_alpha(31);
    pub const ACCENT_TINT_HOVER: C = super::accent_alpha(46);
    /// Text and border of accent-tinted buttons.
    pub const ACCENT_SOFT: C = super::accent_over(super::TEXT, 141);
    pub const ACCENT_TINT_LINE: C = super::accent_alpha(89);
    /// Solid accent buttons on hover.
    pub const ACCENT_HOVER: C = super::accent_over(super::TEXT, 220);
    pub const RING_HOVER: C = C::from_rgba_premultiplied(179, 179, 179, 179);
    pub const FRAME_HOVER: C = C::from_rgba_premultiplied(31, 31, 31, 31);
    pub const CLOSE: C = C::from_rgb(224, 27, 36);
    pub const MONITOR_HOVER: C = C::from_gray(138);
    pub const MONITOR_ON_HOVER: C = super::accent_over(super::TEXT, 170);
    pub const SWITCH_TIME: f32 = 0.15;
    /// Pen actions panel sliding in, and the option cards sliding out.
    pub const PAGE_TIME: f32 = 0.16;
    pub const PAGE_OPACITY: f32 = 0.65;
    pub const PANEL_SLIDE_TIME: f32 = 0.3;
    /// Quiet period before resizing artwork on the CPU.
    pub const ART_SETTLE_TIME: f64 = 0.15;
    pub const FAST_SWITCH_TIME: f32 = 0.12;
    pub const MONITOR_TIME: f32 = 0.15;
    pub const PRESSURE_TIME: f32 = 0.05;
    pub const OVERLAY_HIDE_TIME: f32 = 0.12;
    pub const OVERLAY_SHOW_TIME: f32 = 0.14;
    pub const OVERLAY_SCALE_TIME: f32 = 0.18;
    pub const OVERLAY_MAP_DELAY: f32 = 0.16;
    pub const OVERLAY_SCALE_START: f32 = 0.9;
    pub const EASE_IN: [f32; 4] = [0.42, 0., 1., 1.];
    pub const EASE_OUT: [f32; 4] = [0., 0., 0.58, 1.];
    pub const OVERLAY_EASE: [f32; 4] = [0.2, 0.8, 0.2, 1.];
    pub const FOCUS_WIDTH: f32 = 2.;
    pub const FOCUS_OFFSET: f32 = 3.;
}
