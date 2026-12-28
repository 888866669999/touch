//! The settings window's Claude-style palette: warm neutral surfaces with a terracotta accent, in a
//! light and a dark variant, plus the helpers that blend between them while the Windows theme changes
//! and copy the result into `gpui_component::Theme`.
use gpui::{Hsla, Rgba, px};
use gpui_component::Theme;

/// Linear blend of two sRGB colours; `t = 0` is `a`, `t = 1` is `b` (exactly, not just within
/// rounding). Alpha blends too.
pub fn mix_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    if t <= 0. {
        return a;
    }
    if t >= 1. {
        return b;
    }
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// One colour of the palette, stored as sRGB so the tables read like the design tokens; `Hsla` is
/// what GPUI draws with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token(Rgba);
impl Token {
    const fn hex(hex: u32) -> Self {
        let [_, r, g, b] = hex.to_be_bytes();
        Self(Rgba {
            r: r as f32 / 255.,
            g: g as f32 / 255.,
            b: b as f32 / 255.,
            a: 1.,
        })
    }
    const fn hex_a(hex: u32, a: f32) -> Self {
        let [_, r, g, b] = hex.to_be_bytes();
        Self(Rgba {
            r: r as f32 / 255.,
            g: g as f32 / 255.,
            b: b as f32 / 255.,
            a,
        })
    }
    pub fn mix(self, other: Self, t: f32) -> Self {
        Self(mix_rgba(self.0, other.0, t))
    }
    pub fn hsla(self) -> Hsla {
        self.0.into()
    }
    pub fn rgb(self) -> Rgba {
        self.0
    }
}
impl From<Token> for Hsla {
    fn from(token: Token) -> Self {
        token.hsla()
    }
}
impl From<Token> for Rgba {
    fn from(token: Token) -> Self {
        token.0
    }
}

/// Every colour the settings window paints, in one place. The light and dark variants describe the
/// same hierarchy: surfaces step canvas -> surface -> sunken, text steps ink -> secondary -> tertiary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeTokens {
    /// Window and sidebar background.
    pub canvas: Token,
    /// Cards and the editor panel.
    pub surface: Token,
    /// Inputs, option chips, steppers and slider tracks.
    pub sunken: Token,
    pub border: Token,
    /// Input borders and hover outlines.
    pub border_strong: Token,
    pub ink: Token,
    pub ink_secondary: Token,
    /// Group headings and placeholders.
    pub ink_tertiary: Token,
    /// Terracotta accent for graphics: diagrams, slider fill, switch track, focus rings.
    pub accent: Token,
    /// Accent used where text sits on it.
    pub accent_strong: Token,
    pub accent_hover: Token,
    /// Tinted background of selected rows and chips.
    pub accent_tint: Token,
    pub accent_ring: Token,
    pub primary_foreground: Token,
    pub on_accent: Token,
    pub success: Token,
    pub warning_bg: Token,
    pub warning_border: Token,
    pub warning_ink: Token,
    pub danger: Token,
    pub danger_foreground: Token,
    pub scrollbar: Token,
    pub selection: Token,
    pub switch_off: Token,
    pub switch_thumb: Token,
    pub slider_track: Token,
    pub slider_fill: Token,
    pub caret: Token,
    pub link: Token,
    /// Hover and pressed backgrounds for neutral controls.
    pub hover: Token,
    pub pressed: Token,
    /// Soft shadow under raised controls.
    pub shadow: Token,
}

pub const LIGHT: ThemeTokens = ThemeTokens {
    canvas: Token::hex(0xF5F3EC),
    surface: Token::hex(0xFDFCF9),
    sunken: Token::hex(0xF1EFE8),
    border: Token::hex(0xE5E1D6),
    border_strong: Token::hex(0xD5D0C3),
    ink: Token::hex(0x1F1E1D),
    ink_secondary: Token::hex(0x6F6D66),
    ink_tertiary: Token::hex(0x8A867C),
    accent: Token::hex(0xD97757),
    accent_strong: Token::hex(0xB55636),
    accent_hover: Token::hex(0xCB6A4A),
    accent_tint: Token::hex(0xF6E6DD),
    accent_ring: Token::hex(0xD97757),
    primary_foreground: Token::hex(0x1F1E1D),
    on_accent: Token::hex(0x1F1E1D),
    success: Token::hex(0x5C8A5A),
    warning_bg: Token::hex(0xFBF0D9),
    warning_border: Token::hex(0xE8D5A8),
    warning_ink: Token::hex(0x5C4314),
    danger: Token::hex(0xA23B2A),
    danger_foreground: Token::hex(0xFFFFFF),
    scrollbar: Token::hex(0xC9C4B8),
    selection: Token::hex(0xF3D9CC),
    switch_off: Token::hex(0xD9D4C7),
    switch_thumb: Token::hex(0xFFFFFF),
    slider_track: Token::hex(0xE2DED3),
    slider_fill: Token::hex(0xD97757),
    caret: Token::hex(0xB55636),
    link: Token::hex(0xB55636),
    hover: Token::hex(0xECE8DE),
    pressed: Token::hex(0xE2DDD1),
    shadow: Token::hex_a(0x1F1E1D, 0.06),
};

pub const DARK: ThemeTokens = ThemeTokens {
    canvas: Token::hex(0x1C1B1A),
    surface: Token::hex(0x2A2927),
    sunken: Token::hex(0x232221),
    border: Token::hex(0x3B3937),
    border_strong: Token::hex(0x4C4A46),
    ink: Token::hex(0xF2EFE6),
    ink_secondary: Token::hex(0xB9B5A8),
    ink_tertiary: Token::hex(0x8F8B82),
    accent: Token::hex(0xE08B6C),
    accent_strong: Token::hex(0xC96442),
    accent_hover: Token::hex(0xE99A7D),
    accent_tint: Token::hex(0x3B2C25),
    accent_ring: Token::hex(0xE08B6C),
    primary_foreground: Token::hex(0x1F120D),
    on_accent: Token::hex(0xF2EFE6),
    success: Token::hex(0x8FBC8F),
    warning_bg: Token::hex(0x3A2E1A),
    warning_border: Token::hex(0x5A4A2A),
    warning_ink: Token::hex(0xF2D8A7),
    danger: Token::hex(0xF08A7A),
    danger_foreground: Token::hex(0x1F120D),
    scrollbar: Token::hex(0x55524E),
    selection: Token::hex(0x5A3A2C),
    switch_off: Token::hex(0x4A4844),
    switch_thumb: Token::hex(0xF7F3EA),
    slider_track: Token::hex(0x3E3C39),
    slider_fill: Token::hex(0xE08B6C),
    caret: Token::hex(0xE08B6C),
    link: Token::hex(0xE08B6C),
    hover: Token::hex(0x302F2C),
    pressed: Token::hex(0x373531),
    shadow: Token::hex_a(0x000000, 0.35),
};

#[cfg(test)]
impl Default for ThemeTokens {
    fn default() -> Self {
        LIGHT
    }
}

impl ThemeTokens {
    /// Blends every token from `self` to `other`; `t` is clamped to 0..=1.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let m = |a: Token, b: Token| a.mix(b, t);
        Self {
            canvas: m(self.canvas, other.canvas),
            surface: m(self.surface, other.surface),
            sunken: m(self.sunken, other.sunken),
            border: m(self.border, other.border),
            border_strong: m(self.border_strong, other.border_strong),
            ink: m(self.ink, other.ink),
            ink_secondary: m(self.ink_secondary, other.ink_secondary),
            ink_tertiary: m(self.ink_tertiary, other.ink_tertiary),
            accent: m(self.accent, other.accent),
            accent_strong: m(self.accent_strong, other.accent_strong),
            accent_hover: m(self.accent_hover, other.accent_hover),
            accent_tint: m(self.accent_tint, other.accent_tint),
            accent_ring: m(self.accent_ring, other.accent_ring),
            primary_foreground: m(self.primary_foreground, other.primary_foreground),
            on_accent: m(self.on_accent, other.on_accent),
            success: m(self.success, other.success),
            warning_bg: m(self.warning_bg, other.warning_bg),
            warning_border: m(self.warning_border, other.warning_border),
            warning_ink: m(self.warning_ink, other.warning_ink),
            danger: m(self.danger, other.danger),
            danger_foreground: m(self.danger_foreground, other.danger_foreground),
            scrollbar: m(self.scrollbar, other.scrollbar),
            selection: m(self.selection, other.selection),
            switch_off: m(self.switch_off, other.switch_off),
            switch_thumb: m(self.switch_thumb, other.switch_thumb),
            slider_track: m(self.slider_track, other.slider_track),
            slider_fill: m(self.slider_fill, other.slider_fill),
            caret: m(self.caret, other.caret),
            link: m(self.link, other.link),
            hover: m(self.hover, other.hover),
            pressed: m(self.pressed, other.pressed),
            shadow: m(self.shadow, other.shadow),
        }
    }
    /// Replaces the tokens that accent things (accent, selection tint, slider, caret, link) with the
    /// blend of `from` and `to` at `a`. Used for the faster 120 ms accent half of the transition.
    fn with_accents(self, from: Self, to: Self, a: f32) -> Self {
        let m = |x: Token, y: Token| x.mix(y, a);
        Self {
            accent: m(from.accent, to.accent),
            accent_strong: m(from.accent_strong, to.accent_strong),
            accent_hover: m(from.accent_hover, to.accent_hover),
            accent_tint: m(from.accent_tint, to.accent_tint),
            accent_ring: m(from.accent_ring, to.accent_ring),
            on_accent: m(from.on_accent, to.on_accent),
            slider_fill: m(from.slider_fill, to.slider_fill),
            caret: m(from.caret, to.caret),
            link: m(from.link, to.link),
            ..self
        }
    }

    /// Copies the palette into the gpui-component global theme so its Button, Switch, Slider and Input
    /// draw with it. `Theme::change` resets every colour, so apply again after calling it.
    pub fn apply(&self, theme: &mut Theme) {
        let colors = &mut theme.colors;
        colors.background = self.surface.into();
        colors.foreground = self.ink.into();
        colors.border = self.border_strong.into();
        colors.input = self.border_strong.into();
        colors.primary = self.accent.into();
        colors.primary_hover = self.accent_hover.into();
        colors.primary_active = self.accent_strong.into();
        colors.primary_foreground = self.primary_foreground.into();
        colors.secondary = self.sunken.into();
        colors.secondary_foreground = self.ink.into();
        colors.secondary_hover = self.hover.into();
        colors.secondary_active = self.pressed.into();
        colors.muted = self.sunken.into();
        colors.muted_foreground = self.ink_tertiary.into();
        colors.accent = self.accent_tint.into();
        colors.accent_foreground = self.on_accent.into();
        colors.switch = self.switch_off.into();
        colors.switch_thumb = self.switch_thumb.into();
        colors.slider_bar = self.slider_fill.into();
        colors.slider_thumb = self.switch_thumb.into();
        colors.link = self.link.into();
        colors.link_hover = self.accent_hover.into();
        colors.link_active = self.accent_strong.into();
        colors.danger = self.danger.into();
        colors.danger_hover = self.danger.into();
        colors.danger_active = self.danger.into();
        colors.danger_foreground = self.danger_foreground.into();
        colors.warning = self.warning_border.into();
        colors.warning_hover = self.warning_border.into();
        colors.warning_active = self.warning_border.into();
        colors.warning_foreground = self.warning_ink.into();
        colors.success = self.success.into();
        colors.success_hover = self.success.into();
        colors.success_active = self.success.into();
        colors.ring = self.accent_ring.into();
        colors.selection = self.selection.into();
        colors.caret = self.caret.into();
        colors.scrollbar = self.scrollbar.into();
        colors.scrollbar_thumb = self.scrollbar.into();
        colors.scrollbar_thumb_hover = self.border_strong.into();
        colors.list_active = self.accent_tint.into();
        colors.list_hover = self.hover.into();
        colors.sidebar = self.canvas.into();
        colors.sidebar_foreground = self.ink.into();
        colors.sidebar_border = self.border.into();
        colors.sidebar_accent = self.accent_tint.into();
        colors.sidebar_accent_foreground = self.on_accent.into();
        theme.radius = px(8.);
        theme.radius_lg = px(12.);
    }
}

/// Duration of the surface/ink part of a theme switch, in milliseconds.
pub const THEME_MS: f32 = 180.;
/// Duration of the accent part of a theme switch, in milliseconds.
pub const ACCENT_MS: f32 = 120.;
/// Duration of the content fade when the selected gesture or page changes, in milliseconds.
pub const TAB_FADE_MS: f32 = 140.;

/// Solves a CSS-style `cubic-bezier(x1, y1, x2, y2)` for `y` at progress `x` in 0..=1. Newton's
/// method on the x polynomial, with bisection as the fallback.
pub fn cubic_bezier(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let x = x.clamp(0., 1.);
    if x == 0. || x == 1. {
        return x;
    }
    let bx = |t: f32| 3. * (1. - t) * (1. - t) * t * x1 + 3. * (1. - t) * t * t * x2 + t * t * t;
    let by = |t: f32| 3. * (1. - t) * (1. - t) * t * y1 + 3. * (1. - t) * t * t * y2 + t * t * t;
    let dbx = |t: f32| {
        3. * (1. - t) * (1. - t) * x1 + 6. * (1. - t) * t * (x2 - x1) + 3. * t * t * (1. - x2)
    };
    let mut guess = x;
    for _ in 0..8 {
        let err = bx(guess) - x;
        if err.abs() < 1e-5 {
            return by(guess);
        }
        let slope = dbx(guess);
        if slope.abs() < 1e-6 {
            break;
        }
        guess = (guess - err / slope).clamp(0., 1.);
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if bx(mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    by((lo + hi) / 2.)
}

/// The standard curve for the 180 ms surface/ink transition: cubic-bezier(0.4, 0, 0.2, 1).
pub fn ease_standard(t: f32) -> f32 {
    cubic_bezier(t, 0.4, 0.0, 0.2, 1.0)
}
/// Decelerate curve for the 120 ms accent half: cubic-bezier(0.2, 0, 0, 1).
pub fn ease_out(t: f32) -> f32 {
    cubic_bezier(t, 0.2, 0.0, 0.0, 1.0)
}
/// Decelerate curve for the 140 ms tab-content fade: cubic-bezier(0, 0, 0.2, 1).
pub fn ease_decelerate(t: f32) -> f32 {
    cubic_bezier(t, 0.0, 0.0, 0.2, 1.0)
}

/// The palette `t` (0..=1) of the way through a switch from `from` to `to`: surfaces, ink and borders
/// follow the standard curve over 180 ms, while accents follow the decelerate curve over 120 ms so
/// they arrive first.
pub fn blended(from: ThemeTokens, to: ThemeTokens, t: f32) -> ThemeTokens {
    let t = t.clamp(0., 1.);
    let base = from.mix(to, ease_standard(t));
    let accent_t = ease_out((t * THEME_MS / ACCENT_MS).clamp(0., 1.));
    base.with_accents(from, to, accent_t)
}

/// The static palette for the Windows light/dark flag.
pub fn for_light(light: bool) -> ThemeTokens {
    if light { LIGHT } else { DARK }
}

/// Copies `tokens` into the global gpui-component theme, so every Button, Switch, Slider and Input
/// picks up this frame's colours on the next draw.
pub fn apply_global(cx: &mut gpui::App, tokens: &ThemeTokens) {
    tokens.apply(cx.global_mut::<Theme>());
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::rgb;

    fn close(a: Hsla, b: Hsla) -> bool {
        (a.h - b.h).abs() < 1e-3
            && (a.s - b.s).abs() < 1e-3
            && (a.l - b.l).abs() < 1e-3
            && (a.a - b.a).abs() < 1e-4
    }
    fn lum(c: Token) -> f32 {
        0.2126 * c.0.r + 0.7152 * c.0.g + 0.0722 * c.0.b
    }
    fn gap(a: Token, b: Token) -> f32 {
        (a.0.r - b.0.r).abs() + (a.0.g - b.0.g).abs() + (a.0.b - b.0.b).abs()
    }

    #[test]
    fn mix_endpoints_and_monotonicity() {
        for (a, b) in [
            (LIGHT.canvas, DARK.canvas),
            (LIGHT.surface, DARK.surface),
            (LIGHT.sunken, DARK.sunken),
            (LIGHT.border, DARK.border),
            (LIGHT.ink, DARK.ink),
            (LIGHT.ink_secondary, DARK.ink_secondary),
            (LIGHT.accent, DARK.accent),
            (LIGHT.warning_bg, DARK.warning_bg),
        ] {
            assert_eq!(a.mix(b, 0.), a);
            assert_eq!(a.mix(b, 1.), b);
            assert_eq!(a.mix(b, -1.), a);
            assert_eq!(a.mix(b, 2.), b);
            assert_ne!(a, b);
            let forward = lum(b) > lum(a);
            let mut last = lum(a.mix(b, 0.));
            for i in 1..=20 {
                let next = lum(a.mix(b, i as f32 / 20.));
                if forward {
                    assert!(next >= last - 1e-4, "{a:?} at {i}");
                } else {
                    assert!(next <= last + 1e-4, "{a:?} at {i}");
                }
                last = next;
            }
        }
        // mix_rgba is linear in each channel.
        let a = rgb(0x000000);
        let b = rgb(0xFFFFFF);
        let mid = mix_rgba(a, b, 0.5);
        assert!((mid.r - 0.5).abs() < 1e-4);
        assert!((mid.a - 1.0).abs() < 1e-4);
        // Opaque tokens stay opaque; the translucent shadow token keeps its alpha blend.
        assert_eq!(LIGHT.ink.mix(DARK.ink, 0.5).0.a, 1.0);
        assert!((LIGHT.shadow.mix(DARK.shadow, 0.5).0.a - ((0.06 + 0.35) / 2.)).abs() < 1e-4);
    }

    #[test]
    fn blended_hits_both_ends_and_accent_leads() {
        let start = blended(LIGHT, DARK, 0.);
        assert_eq!(start, LIGHT);
        let end = blended(LIGHT, DARK, 1.);
        assert_eq!(end, DARK);
        // Halfway through, the accent has already gone further to the dark value than the surface.
        let mid = blended(LIGHT, DARK, 0.5);
        let accent_done = gap(LIGHT.accent, mid.accent) / gap(LIGHT.accent, DARK.accent);
        let surface_done = gap(LIGHT.surface, mid.surface) / gap(LIGHT.surface, DARK.surface);
        assert!(
            accent_done > surface_done,
            "accent {accent_done} surface {surface_done}"
        );
        // Non-accent tokens follow the standard curve on their own.
        assert_eq!(
            mid.border_strong,
            LIGHT
                .border_strong
                .mix(DARK.border_strong, ease_standard(0.5))
        );
        // Progress is monotone for the surface token.
        let mut last = gap(LIGHT.surface, LIGHT.surface);
        for i in 1..=20 {
            let v = gap(LIGHT.surface, blended(LIGHT, DARK, i as f32 / 20.).surface);
            assert!(v >= last - 1e-4);
            last = v;
        }
    }

    #[test]
    fn curves_start_at_zero_and_end_at_one_monotonically() {
        for curve in [ease_standard, ease_out, ease_decelerate] {
            assert!((curve(0.) - 0.).abs() < 1e-4);
            assert!((curve(1.) - 1.).abs() < 1e-4);
            let mut last = 0.;
            for i in 1..=64 {
                let v = curve(i as f32 / 64.);
                assert!(v >= last - 1e-4, "curve not monotone at {i}: {v} < {last}");
                assert!((0. ..=1.).contains(&v));
                last = v;
            }
        }
        // Decelerate curves are ahead of the standard one in the middle.
        assert!(ease_out(0.25) > ease_standard(0.25));
        assert!(ease_decelerate(0.25) > 0.25);
        assert_eq!(cubic_bezier(0.5, 0.4, 0.0, 0.2, 1.0), ease_standard(0.5));
    }

    #[test]
    fn palette_maps_into_gpui_component_theme() {
        let mut theme = Theme::default();
        LIGHT.apply(&mut theme);
        let light = LIGHT;
        assert!(close(theme.colors.background, light.surface.into()));
        assert!(close(theme.colors.foreground, light.ink.into()));
        assert!(close(theme.colors.border, light.border_strong.into()));
        assert!(close(theme.colors.input, light.border_strong.into()));
        assert!(close(theme.colors.primary, light.accent.into()));
        assert!(close(theme.colors.primary_hover, light.accent_hover.into()));
        assert!(close(
            theme.colors.primary_active,
            light.accent_strong.into()
        ));
        assert!(close(
            theme.colors.primary_foreground,
            light.primary_foreground.into()
        ));
        assert!(close(theme.colors.secondary, light.sunken.into()));
        assert!(close(theme.colors.secondary_foreground, light.ink.into()));
        assert!(close(theme.colors.secondary_hover, light.hover.into()));
        assert!(close(theme.colors.secondary_active, light.pressed.into()));
        assert!(close(theme.colors.muted, light.sunken.into()));
        assert!(close(
            theme.colors.muted_foreground,
            light.ink_tertiary.into()
        ));
        assert!(close(theme.colors.accent, light.accent_tint.into()));
        assert!(close(
            theme.colors.accent_foreground,
            light.on_accent.into()
        ));
        assert!(close(theme.colors.switch, light.switch_off.into()));
        assert!(close(theme.colors.switch_thumb, light.switch_thumb.into()));
        assert!(close(theme.colors.slider_bar, light.slider_fill.into()));
        assert!(close(theme.colors.slider_thumb, light.switch_thumb.into()));
        assert!(close(theme.colors.link, light.link.into()));
        assert!(close(theme.colors.link_hover, light.accent_hover.into()));
        assert!(close(theme.colors.link_active, light.accent_strong.into()));
        assert!(close(theme.colors.danger, light.danger.into()));
        assert!(close(
            theme.colors.danger_foreground,
            light.danger_foreground.into()
        ));
        assert!(close(theme.colors.warning, light.warning_border.into()));
        assert!(close(
            theme.colors.warning_foreground,
            light.warning_ink.into()
        ));
        assert!(close(theme.colors.success, light.success.into()));
        assert!(close(theme.colors.ring, light.accent_ring.into()));
        assert!(close(theme.colors.selection, light.selection.into()));
        assert!(close(theme.colors.caret, light.caret.into()));
        assert!(close(theme.colors.scrollbar_thumb, light.scrollbar.into()));
        assert!(close(
            theme.colors.scrollbar_thumb_hover,
            light.border_strong.into()
        ));
        assert!(close(theme.colors.list_active, light.accent_tint.into()));
        assert!(close(theme.colors.list_hover, light.hover.into()));
        assert!(close(theme.colors.sidebar, light.canvas.into()));
        assert!(close(theme.colors.sidebar_border, light.border.into()));
        assert!(close(
            theme.colors.sidebar_accent_foreground,
            light.on_accent.into()
        ));
        assert_eq!(theme.radius, px(8.));
        assert_eq!(theme.radius_lg, px(12.));

        DARK.apply(&mut theme);
        let dark = DARK;
        assert!(close(theme.colors.background, dark.surface.into()));
        assert!(close(theme.colors.primary, dark.accent.into()));
        assert!(close(
            theme.colors.primary_foreground,
            dark.primary_foreground.into()
        ));
        assert!(close(theme.colors.sidebar, dark.canvas.into()));
        assert!(close(theme.colors.slider_bar, dark.slider_fill.into()));
        assert!(close(theme.colors.foreground, dark.ink.into()));

        // Halfway between the palettes the mapped background sits at the midpoint, and the radius
        // stays put through every frame.
        let mid = LIGHT.mix(DARK, 0.5);
        mid.apply(&mut theme);
        let mid_hsla: Hsla = mid.surface.into();
        assert!(close(theme.colors.background, mid_hsla));
        let lr: Rgba = light.surface.into();
        let dr: Rgba = dark.surface.into();
        let mr: Rgba = mid.surface.into();
        assert!((mr.r - (lr.r + dr.r) / 2.).abs() < 1e-4);
        assert_eq!(theme.radius, px(8.));
        assert_eq!(theme.radius_lg, px(12.));
    }

    #[test]
    fn design_values_are_pinned() {
        assert_eq!(LIGHT.accent.0, rgb(0xD97757));
        assert_eq!(DARK.accent.0, rgb(0xE08B6C));
        assert_eq!(LIGHT.primary_foreground.0, rgb(0x1F1E1D));
        assert_eq!(DARK.primary_foreground.0, rgb(0x1F120D));
        assert_eq!(LIGHT.canvas.0, rgb(0xF5F3EC));
        assert_eq!(DARK.canvas.0, rgb(0x1C1B1A));
        assert_eq!(LIGHT.surface.0, rgb(0xFDFCF9));
        assert_eq!(DARK.surface.0, rgb(0x2A2927));
    }
}
