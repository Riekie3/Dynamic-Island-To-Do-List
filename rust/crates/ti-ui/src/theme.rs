//! Theme colours. Placeholders from TaskIsland until step R2.1 puts TaskIsland's own colours here.

use crate::graphics::Color;

/// Const helper to build a [`Color`] from straight 8-bit `ARGB` hex components
/// (matching WPF `#AARRGGBB` / `#RRGGBB` literal order).
pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Color {
    Color::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        a as f32 / 255.0,
    )
}

/// Const helper to build an opaque [`Color`] from 8-bit `RGB`.
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    argb(0xFF, r, g, b)
}

/// Drop shadow parameters matching WPF `DropShadowEffect` tokens in `Tokens.xaml`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowToken {
    pub blur_radius: f32,
    pub shadow_depth: f32,
    pub opacity: f32,
    pub color: Color,
}

/// Shared non-theme tokens from `src/TaskIsland.App/Themes/Tokens.xaml`.
pub mod tokens {
    use super::{Color, ShadowToken, argb, rgb};

    // Radii
    /// `RadiusSmall`
    pub const RADIUS_SMALL: f32 = 8.0;
    /// `RadiusMedium`
    pub const RADIUS_MEDIUM: f32 = 16.0;
    /// `RadiusLarge`
    pub const RADIUS_LARGE: f32 = 24.0;
    /// `RadiusXLarge`
    pub const RADIUS_XLARGE: f32 = 28.0;

    // Typography
    /// `FontBody`
    pub const FONT_BODY: &str = "Segoe UI Variable Text";
    /// `FontDisplay`
    pub const FONT_DISPLAY: &str = "Segoe UI Variable Display";
    /// Fallback font when Segoe UI Variable is not installed
    pub const FONT_FALLBACK: &str = "Segoe UI";

    // Solid Colors
    /// `ColorTextPrimary` / `BrushTextPrimary` (#FFFFFFFF)
    pub const COLOR_TEXT_PRIMARY: Color = argb(0xFF, 0xFF, 0xFF, 0xFF);
    /// `ColorTextSecondary` / `BrushTextSecondary` (#CCFFFFFF)
    pub const COLOR_TEXT_SECONDARY: Color = argb(0xCC, 0xFF, 0xFF, 0xFF);
    /// `ColorTextMuted` / `BrushTextMuted` (#80FFFFFF)
    pub const COLOR_TEXT_MUTED: Color = argb(0x80, 0xFF, 0xFF, 0xFF);
    /// `ColorAccentBlue` / `BrushAccent` (#3B6FE0)
    pub const COLOR_ACCENT_BLUE: Color = rgb(0x3B, 0x6F, 0xE0);
    /// `ColorAccentPurple` (#8B5CF6)
    pub const COLOR_ACCENT_PURPLE: Color = rgb(0x8B, 0x5C, 0xF6);
    /// `ColorAccentRed` (#EF4444)
    pub const COLOR_ACCENT_RED: Color = rgb(0xEF, 0x44, 0x44);
    /// `ColorAccentGreen` (#10B981)
    pub const COLOR_ACCENT_GREEN: Color = rgb(0x10, 0xB9, 0x81);
    /// `ColorAccentAmber` (#F59E0B)
    pub const COLOR_ACCENT_AMBER: Color = rgb(0xF5, 0x9E, 0x0B);

    // Glass Surface Brushes
    /// `BrushGlassSurface` (#D9162444)
    pub const BRUSH_GLASS_SURFACE: Color = argb(0xD9, 0x16, 0x24, 0x44);
    /// `BrushGlassBorder` (#4DFFFFFF)
    pub const BRUSH_GLASS_BORDER: Color = argb(0x4D, 0xFF, 0xFF, 0xFF);
    /// `BrushGlassBorderBright` (#80FFFFFF)
    pub const BRUSH_GLASS_BORDER_BRIGHT: Color = argb(0x80, 0xFF, 0xFF, 0xFF);
    /// `BrushGlassHover` (#2EFFFFFF)
    pub const BRUSH_GLASS_HOVER: Color = argb(0x2E, 0xFF, 0xFF, 0xFF);
    /// `BrushGlassSelected` (#4DFFFFFF)
    pub const BRUSH_GLASS_SELECTED: Color = argb(0x4D, 0xFF, 0xFF, 0xFF);
    /// `BrushGlassInput` (#26FFFFFF)
    pub const BRUSH_GLASS_INPUT: Color = argb(0x26, 0xFF, 0xFF, 0xFF);

    // Gradient Glass Brushes
    /// `BrushPopupBackground` offset 0 (#E61A2B52)
    pub const POPUP_BACKGROUND_START: Color = argb(0xE6, 0x1A, 0x2B, 0x52);
    /// `BrushPopupBackground` offset 1 (#E6101B36)
    pub const POPUP_BACKGROUND_END: Color = argb(0xE6, 0x10, 0x1B, 0x36);
    /// `BrushFolderPlate` offset 0 (#66FFFFFF)
    pub const FOLDER_PLATE_START: Color = argb(0x66, 0xFF, 0xFF, 0xFF);
    /// `BrushFolderPlate` offset 1 (#26FFFFFF)
    pub const FOLDER_PLATE_END: Color = argb(0x26, 0xFF, 0xFF, 0xFF);
    /// `BrushTopGloss` offset 0 (#40FFFFFF)
    pub const TOP_GLOSS_START: Color = argb(0x40, 0xFF, 0xFF, 0xFF);
    /// `BrushTopGloss` offset 1 (#00FFFFFF)
    pub const TOP_GLOSS_END: Color = argb(0x00, 0xFF, 0xFF, 0xFF);

    // Drop Shadows
    /// `ShadowText` (BlurRadius=4, ShadowDepth=1, Opacity=0.6, Color=Black)
    pub const SHADOW_TEXT: ShadowToken = ShadowToken {
        blur_radius: 4.0,
        shadow_depth: 1.0,
        opacity: 0.6,
        color: rgb(0x00, 0x00, 0x00),
    };
    /// `ShadowPopup` (BlurRadius=32, ShadowDepth=8, Opacity=0.45, Color=#0A1028)
    pub const SHADOW_POPUP: ShadowToken = ShadowToken {
        blur_radius: 32.0,
        shadow_depth: 8.0,
        opacity: 0.45,
        color: rgb(0x0A, 0x10, 0x28),
    };
    /// `ShadowTile` (BlurRadius=18, ShadowDepth=4, Opacity=0.25, Color=#1E46C8)
    pub const SHADOW_TILE: ShadowToken = ShadowToken {
        blur_radius: 18.0,
        shadow_depth: 4.0,
        opacity: 0.25,
        color: rgb(0x1E, 0x46, 0xC8),
    };

    // Durations (milliseconds)
    /// `DurationFast` (0:0:0.120)
    pub const DURATION_FAST_MS: u32 = 120;
    /// `DurationNormal` (0:0:0.200)
    pub const DURATION_NORMAL_MS: u32 = 200;
    /// `DurationSlow` (0:0:0.320)
    pub const DURATION_SLOW_MS: u32 = 320;
}

/// Complete chrome palette shared by Settings, menus, and dialogs, porting
/// every key of `Themes/ThemeDark.xaml` and `Themes/ThemeLight.xaml`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeColors {
    // Ink
    /// `ChromeText`
    pub chrome_text: Color,
    /// `ChromeTextSecondary`
    pub chrome_text_secondary: Color,
    /// `ChromeTextMuted`
    pub chrome_text_muted: Color,
    /// `ChromeLink`
    pub chrome_link: Color,

    // Surfaces
    /// `ChromeCard`
    pub chrome_card: Color,
    /// `ChromeCardBorder`
    pub chrome_card_border: Color,
    /// `ChromeRow`
    pub chrome_row: Color,
    /// `ChromeSidebar`
    pub chrome_sidebar: Color,
    /// `ChromeDivider`
    pub chrome_divider: Color,

    // Buttons, inputs, tracks
    /// `ChromeControl`
    pub chrome_control: Color,
    /// `ChromeControlHover`
    pub chrome_control_hover: Color,
    /// `ChromeControlPressed`
    pub chrome_control_pressed: Color,
    /// `ChromeControlBorder`
    pub chrome_control_border: Color,
    /// `ChromeInput`
    pub chrome_input: Color,
    /// `ChromeInputFocus`
    pub chrome_input_focus: Color,
    /// `ChromeTrack`
    pub chrome_track: Color,
    /// `ChromeKnob`
    pub chrome_knob: Color,

    // Selected state
    /// `ChromeAccent`
    pub chrome_accent: Color,
    /// `ChromeAccentHover`
    pub chrome_accent_hover: Color,
    /// `ChromeAccentBorder`
    pub chrome_accent_border: Color,
    /// `ChromeAccentText`
    pub chrome_accent_text: Color,
    /// `ChromeFocus`
    pub chrome_focus: Color,
    /// `ChromeSliderFill`
    pub chrome_slider_fill: Color,

    // Status
    /// `ChromeOk`
    pub chrome_ok: Color,
    /// `ChromeWarn`
    pub chrome_warn: Color,
    /// `ChromeDanger`
    pub chrome_danger: Color,
    /// `ChromeDangerFill`
    pub chrome_danger_fill: Color,
    /// `ChromeDangerSolid`
    pub chrome_danger_solid: Color,

    // Menus
    /// `ChromeMenu` gradient stop 0
    pub chrome_menu_start: Color,
    /// `ChromeMenu` gradient stop 1
    pub chrome_menu_end: Color,
    /// `ChromeMenuBorder`
    pub chrome_menu_border: Color,
    /// `ChromeMenuHover`
    pub chrome_menu_hover: Color,

    /// `ChromeShadowColor`
    pub chrome_shadow_color: Color,
}

impl ThemeColors {
    /// Ported verbatim from `src/TaskIsland.App/Themes/ThemeDark.xaml`.
    pub const DARK: Self = Self {
        chrome_text: argb(0xFF, 0xFF, 0xFF, 0xFF),
        chrome_text_secondary: argb(0xE0, 0xFF, 0xFF, 0xFF),
        chrome_text_muted: argb(0xA6, 0xFF, 0xFF, 0xFF),
        chrome_link: rgb(0x9C, 0xC4, 0xFF),

        chrome_card: argb(0x26, 0xFF, 0xFF, 0xFF),
        chrome_card_border: argb(0x38, 0xFF, 0xFF, 0xFF),
        chrome_row: argb(0x1A, 0xFF, 0xFF, 0xFF),
        chrome_sidebar: argb(0x14, 0xFF, 0xFF, 0xFF),
        chrome_divider: argb(0x33, 0xFF, 0xFF, 0xFF),

        chrome_control: argb(0x2E, 0xFF, 0xFF, 0xFF),
        chrome_control_hover: argb(0x47, 0xFF, 0xFF, 0xFF),
        chrome_control_pressed: argb(0x1F, 0xFF, 0xFF, 0xFF),
        chrome_control_border: argb(0x4D, 0xFF, 0xFF, 0xFF),
        chrome_input: argb(0x26, 0xFF, 0xFF, 0xFF),
        chrome_input_focus: argb(0x38, 0xFF, 0xFF, 0xFF),
        chrome_track: argb(0x59, 0xFF, 0xFF, 0xFF),
        chrome_knob: argb(0xFF, 0xFF, 0xFF, 0xFF),

        chrome_accent: rgb(0x2F, 0x6F, 0xE4),
        chrome_accent_hover: rgb(0x41, 0x80, 0xF2),
        chrome_accent_border: argb(0x8C, 0xFF, 0xFF, 0xFF),
        chrome_accent_text: argb(0xFF, 0xFF, 0xFF, 0xFF),
        chrome_focus: argb(0xFF, 0xFF, 0xFF, 0xFF),
        chrome_slider_fill: rgb(0xD2, 0xE2, 0xFF),

        chrome_ok: rgb(0x4B, 0xE0, 0x8F),
        chrome_warn: rgb(0xFF, 0xB5, 0x47),
        chrome_danger: rgb(0xFF, 0x7B, 0x72),
        chrome_danger_fill: argb(0x33, 0xFF, 0x5A, 0x4F),
        chrome_danger_solid: rgb(0xE0, 0x47, 0x4C),

        chrome_menu_start: argb(0xF5, 0x1C, 0x34, 0x66),
        chrome_menu_end: argb(0xF5, 0x12, 0x24, 0x48),
        chrome_menu_border: argb(0x66, 0xFF, 0xFF, 0xFF),
        chrome_menu_hover: argb(0x40, 0xFF, 0xFF, 0xFF),

        chrome_shadow_color: rgb(0x0A, 0x10, 0x28),
    };

    /// Ported verbatim from `src/TaskIsland.App/Themes/ThemeLight.xaml`.
    pub const LIGHT: Self = Self {
        chrome_text: argb(0xFF, 0x14, 0x22, 0x3F),
        chrome_text_secondary: argb(0xFF, 0x2B, 0x3C, 0x60),
        chrome_text_muted: argb(0xFF, 0x4A, 0x5C, 0x82),
        chrome_link: rgb(0x1F, 0x5B, 0xD6),

        chrome_card: argb(0x99, 0xFF, 0xFF, 0xFF),
        chrome_card_border: argb(0xCC, 0xFF, 0xFF, 0xFF),
        chrome_row: argb(0x80, 0xFF, 0xFF, 0xFF),
        chrome_sidebar: argb(0x66, 0xFF, 0xFF, 0xFF),
        chrome_divider: argb(0x2E, 0x14, 0x22, 0x3F),

        chrome_control: argb(0xB3, 0xFF, 0xFF, 0xFF),
        chrome_control_hover: argb(0xE6, 0xFF, 0xFF, 0xFF),
        chrome_control_pressed: argb(0x80, 0xFF, 0xFF, 0xFF),
        chrome_control_border: argb(0x66, 0x85, 0xA3, 0xD6),
        chrome_input: argb(0xCC, 0xFF, 0xFF, 0xFF),
        chrome_input_focus: argb(0xF2, 0xFF, 0xFF, 0xFF),
        chrome_track: argb(0x8C, 0x8C, 0xA6, 0xD6),
        chrome_knob: argb(0xFF, 0xFF, 0xFF, 0xFF),

        chrome_accent: rgb(0x2A, 0x62, 0xCE),
        chrome_accent_hover: rgb(0x3A, 0x74, 0xE2),
        chrome_accent_border: argb(0xB3, 0xFF, 0xFF, 0xFF),
        chrome_accent_text: argb(0xFF, 0xFF, 0xFF, 0xFF),
        chrome_focus: argb(0xFF, 0x14, 0x22, 0x3F),
        chrome_slider_fill: rgb(0x2A, 0x62, 0xCE),

        chrome_ok: rgb(0x0E, 0x8F, 0x55),
        chrome_warn: rgb(0xB4, 0x5F, 0x06),
        chrome_danger: rgb(0xC2, 0x33, 0x2B),
        chrome_danger_fill: argb(0x26, 0xD6, 0x38, 0x2E),
        chrome_danger_solid: rgb(0xC9, 0x30, 0x2C),

        chrome_menu_start: argb(0xFA, 0xF8, 0xFB, 0xFF),
        chrome_menu_end: argb(0xFA, 0xE6, 0xEF, 0xFC),
        chrome_menu_border: argb(0x80, 0x85, 0xA3, 0xD6),
        chrome_menu_hover: argb(0x33, 0x26, 0x6A, 0xD6),

        chrome_shadow_color: rgb(0x1B, 0x2D, 0x5E),
    };

    pub const fn for_light(is_light: bool) -> &'static Self {
        if is_light { &Self::LIGHT } else { &Self::DARK }
    }
}
