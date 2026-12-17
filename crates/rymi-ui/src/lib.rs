//! rymi's design-system foundation: the only place colours, type and sizes are chosen, so rymi
//! looks like Rycast. The palettes are Rycast's defaults (Rycast Dark and Rycast Light,
//! `ryanmiville/rycast` `crates/rycast-ui/src/theme.rs`), and the widgets follow Rycast's
//! (`widgets.rs`): the floating action bar with its keycaps, the popover, result rows. Features
//! draw with [`Palette`], [`metrics`], [`type_`], [`icons`] and [`widgets`], never literal colours.

#![forbid(unsafe_code)]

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
    /// The Vim mode badge.
    pub const MODE: TextStyle = TextStyle::new(11.0, 650.0).tracking(0.6);
    /// Small monospace (a pending key, line:column).
    pub const MONO_SMALL: TextStyle = TextStyle::new(12.0, 400.0).mono();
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
}
