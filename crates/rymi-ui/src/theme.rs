//! The palette: every colour rymi draws with, named for what it is for. Rycast's default themes
//! exactly (`ryanmiville/rycast` `crates/rycast-ui/src/theme.rs`, `Palette::base`): neutral
//! translucent surfaces and macOS's greys, with iris (#5e6ad2) as the accent, on near black in
//! dark and light grey in light. Kept in step by hand: a change there is a change here.

use rune::Color;

/// Semantic colours for one appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// The window's surface (translucent: the desktop shows through, blurred on macOS).
    pub background: Color,
    /// The hairline around the window and popovers.
    pub border: Color,
    pub shadow: Color,
    /// Surfaces floating over the note: the header's buttons, the switcher.
    pub raised: Color,
    /// The veil over the note behind the switcher.
    pub dim: Color,
    pub text: Color,
    pub secondary_text: Color,
    pub tertiary_text: Color,
    pub separator: Color,
    /// The picked row's fill, and the Visual selection.
    pub selection: Color,
    pub selection_text: Color,
    /// Keycaps, chips, inline code and plain buttons.
    pub control: Color,
    /// Links, list bullets, task boxes and the Normal-mode cursor.
    pub accent: Color,
    pub focus: Color,
    pub danger: Color,
    pub green: Color,
    pub orange: Color,
    pub purple: Color,
    /// The flash over yanked text: gold (rymi's own; Rycast has no editor).
    pub flash: Color,
    /// A window dot at rest, and macOS's red close dot with its × (rymi's own, as in macOS).
    pub window_dot: Color,
    pub close: Color,
    pub close_ink: Color,
}

fn c(s: &str) -> Color {
    rune::color::hex(s).unwrap_or(Color::TRANSPARENT)
}

impl Palette {
    /// Rycast Dark (`dark`) or Rycast Light.
    pub fn base(dark: bool) -> Palette {
        // Rycast's named hues: one lightness and chroma for every hue, lighter on dark.
        let l = if dark { 0.72 } else { 0.62 };
        let hue = |dl: f32, ch: f32, h: f32| rune::oklch(l + dl, ch, h);
        let (orange, green, purple) = (hue(0.02, 0.17, 55.0), hue(0.0, 0.16, 150.0), hue(-0.02, 0.18, 300.0));
        if dark {
            Palette {
                dark,
                background: c("#0d0d0ff6"),
                border: c("#ffffff24"),
                shadow: c("#00000080"),
                raised: c("#1b1b1e"),
                dim: c("#00000059"),
                text: c("#ececee"),
                secondary_text: c("#8e8e93"),
                tertiary_text: c("#6c6c70"),
                separator: c("#ffffff14"),
                selection: c("#5e6ad22e"),
                selection_text: c("#ffffff"),
                control: c("#ffffff1c"),
                accent: c("#5e6ad2"),
                focus: c("#5e6ad2b3"),
                danger: c("#ff6961"),
                green,
                orange,
                purple,
                flash: rune::oklch(0.82, 0.14, 85.0),
                window_dot: c("#ffffff2e"),
                close: c("#ff5f57"),
                close_ink: c("#4d0000"),
            }
        } else {
            Palette {
                dark,
                background: c("#f7f7f8f0"),
                border: c("#0000001f"),
                shadow: c("#0000004d"),
                raised: c("#ffffff"),
                dim: c("#0000002e"),
                text: c("#1d1d1f"),
                secondary_text: c("#6e6e73"),
                tertiary_text: c("#a1a1a6"),
                separator: c("#0000000f"),
                selection: c("#5e6ad21a"),
                selection_text: c("#1d1d1f"),
                control: c("#0000000f"),
                accent: c("#5e6ad2"),
                focus: c("#5e6ad299"),
                danger: c("#d70015"),
                green,
                orange,
                purple,
                flash: rune::oklch(0.80, 0.16, 85.0),
                window_dot: c("#00000026"),
                close: c("#ff5f57"),
                close_ink: c("#4d0000"),
            }
        }
    }
}
