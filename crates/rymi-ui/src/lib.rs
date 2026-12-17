//! rymi's design-system foundation: the only place colours, type and sizes are chosen, so rymi
//! looks like Rycast. The palettes are Rycast's defaults (Rycast Dark and Rycast Light,
//! `ryanmiville/rycast` `crates/rycast-ui/src/theme.rs`), and the widgets follow Rycast's
//! (`widgets.rs`): the floating action bar with its keycaps, the popover, result rows. Features
//! draw with [`Palette`], [`metrics`], [`type_`], [`icons`] and [`widgets`], never literal colours.

#![forbid(unsafe_code)]

pub mod form;
pub mod icons;
pub mod markdown;
pub mod theme;
pub mod widgets;

pub use theme::Palette;

/// Text styles, Rycast's (`rycast-ui` `style.rs` `types!`).
pub mod type_ {
    use rune::TextStyle;

    /// The switcher's search field.
    pub const SEARCH: TextStyle = TextStyle::new(17.0, 400.0).lh(24.0);
    /// A result row's title and detail.
    pub const ROW: TextStyle = TextStyle::new(14.0, 400.0);
    /// The window's title.
    pub const TITLE: TextStyle = TextStyle::new(13.0, 600.0);
    /// Small labels, keycaps and buttons.
    pub const LABEL: TextStyle = TextStyle::new(12.0, 500.0);
    pub const CAP: TextStyle = TextStyle::new(12.0, 450.0);
    /// The action bar's labels.
    pub const BAR: TextStyle = TextStyle::new(12.5, 450.0);
    /// Section headings.
    pub const HEADING: TextStyle = TextStyle::new(12.5, 450.0);
    /// The editor: Markdown source in monospace, the size of rendered body text.
    pub const EDITOR: TextStyle = TextStyle::new(14.0, 400.0).lh(22.0).mono();

    /// [`EDITOR`] at the text size Settings chose ([`crate::text_scale`]).
    pub fn editor() -> TextStyle {
        crate::text_scale::scaled(EDITOR)
    }

    /// The Settings window's page title, body and caption, and its section headings.
    pub const PAGE_TITLE: TextStyle = TextStyle::new(15.0, 650.0);
    pub const BODY: TextStyle = TextStyle::new(13.0, 400.0).lh(17.0);
    pub const CAPTION: TextStyle = TextStyle::new(11.5, 400.0).lh(15.0);
    pub const SECTION: TextStyle = TextStyle::new(13.0, 600.0);
    pub const GROUP: TextStyle = TextStyle::new(11.0, 600.0);
    /// The Vim mode badge.
    pub const MODE: TextStyle = TextStyle::new(11.0, 650.0).tracking(0.6);
    /// Small monospace (a pending key, line:column).
    pub const MONO_SMALL: TextStyle = TextStyle::new(12.0, 400.0).mono();
}

/// The note's text size (Settings → Appearance → Text size): a factor on the note's type, set by
/// the app before it draws and read by [`markdown::style`] and [`type_::editor`], so the
/// features draw at the chosen size without passing it around. One UI thread, one value.
pub mod text_scale {
    use std::cell::Cell;

    use rune::TextStyle;

    thread_local! {
        static SCALE: Cell<f32> = const { Cell::new(1.0) };
    }

    pub fn set(scale: f32) {
        SCALE.with(|s| s.set(scale));
    }

    pub fn get() -> f32 {
        SCALE.with(Cell::get)
    }

    /// `t` at the current scale: its size and line height, rounded to half points.
    pub fn scaled(t: TextStyle) -> TextStyle {
        let k = get();
        if k == 1.0 {
            return t;
        }
        let half = |v: f32| (v * k * 2.0).round() / 2.0;
        TextStyle { size: half(t.size), line_height: half(t.line_height), ..t }
    }
}

/// Geometry, in points (Rycast's defaults where they exist).
pub mod metrics {
    /// The notes window: a little narrower than Rycast's launcher, taller for a page of text.
    pub const WINDOW: (f32, f32) = (600.0, 680.0);
    pub const PANEL_RADIUS: f32 = 16.0;
    pub const HEADER_HEIGHT: f32 = 46.0;
    pub const ROW_HEIGHT: f32 = 38.0;
    pub const ROW_RADIUS: f32 = 8.0;
    pub const ICON_SIZE: f32 = 22.0;
    pub const BAR_HEIGHT: f32 = 34.0;
    pub const BAR_INSET: f32 = 10.0;
    pub const PILL_RADIUS: f32 = 17.0;
    pub const CONTROL_RADIUS: f32 = 5.0;
    pub const SECTION_HEIGHT: f32 = 28.0;
    /// The band at the window's foot that the action bar floats in.
    pub const FOOT_HEIGHT: f32 = BAR_HEIGHT + 2.0 * BAR_INSET;
    /// The note's margins.
    pub const PAGE_PADDING: f32 = 24.0;
    /// The switcher's width and its list's tallest.
    pub const SWITCHER_WIDTH: f32 = 460.0;
    pub const SWITCHER_LIST_MAX: f32 = 340.0;
    /// The Settings window (Rycast's is 860 × 560; rymi has fewer settings).
    pub const SETTINGS: (f32, f32) = (720.0, 480.0);
}
