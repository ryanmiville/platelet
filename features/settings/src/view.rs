//! Settings' view, shaped like Rycast's Settings (and so macOS System Settings): a floating
//! sidebar with the pages, a toolbar with the page's title, and pages of titled sections whose
//! inset cards hold rows (title, grey subtitle, control at the right).

use rune::{Cx, El, ScrollSpec, Tx, col, el, row, text};
use rune_kit::Markdown;
use rymi_notes::{Appearance, Setting, TextSize, prefs};
use rymi_ui::form::{self, caption, push, section, segment, segments, setting};
use rymi_ui::{Palette, type_, widgets};

use crate::{Chord, Event, Phase, Recorder, SettingsHost, Surface, Tab};

/// The Settings window (or, in a headless scene, the notes window's panel).
pub fn view<H: SettingsHost + 'static>(s: &H, cx: &mut Cx<H>) -> El {
    let p = s.palette(cx.system_dark());
    let Phase::Open { surface, tab, recorder } = *s.settings() else { return el() };
    let mut page = col().w_full().max_w(form::PAGE_MAX_W).min_w(0.0).px(24.0).pt(4.0).pb(28.0).gap(22.0);
    if let Some(e) = s.settings_error() {
        page = page.child(row().w_full().px(10.0).child(text(e).font(type_::BODY).color(p.danger).wrap().w_full()));
    }
    page = match tab {
        Tab::General => general(s, recorder, &p, page),
        Tab::Appearance => appearance(s, &p, page),
    };
    let body = col().key(format!("page-{}", tab.title())).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).scroll_edge_fade(20.0).child(row().w_full().justify_center().child(page));
    let main = col().grow(1.0).min_w(0.0).h_full().child(form::toolbar(tab.title(), &p)).child(body);
    let root = row().w_full().h_full().fill(p.background).child(sidebar::<H>(tab, &p)).child(main);
    match surface {
        Surface::Window => root,
        Surface::InPanel => widgets::panel_surface(root, &p),
    }
}

/// The floating sidebar: room for the traffic lights, then the pages.
fn sidebar<H: SettingsHost + 'static>(picked: Tab, p: &Palette) -> El {
    let mut side = form::sidebar(p).child(el().w_full().h(form::TOP_H - form::SIDEBAR_INSET).window_drag()).child(form::side_heading("rymi", p));
    for tab in Tab::ALL {
        side = side.child(form::side_row(format!("tab-{}", tab.title()), tab.icon(), tab.tint(p), tab.title(), picked == tab, p).on_press(move |s: &mut H, tx: &mut Tx| s.send_settings(Event::Go(tab), tx)));
    }
    row().h_full().padding(form::SIDEBAR_INSET).child(side)
}

/// What a folder button says: the file manager's name.
const SHOW_FOLDER: &str = if cfg!(target_os = "macos") { "Show in Finder" } else { "Open Folder" };

/// A shortcut's field (press it to record a new chord), and Reset once it isn't the default.
fn shortcut<H: SettingsHost + 'static>(key: &str, which: Chord, chord: &str, default: &'static str, recorder: Recorder, p: &Palette) -> El {
    let field = form::shortcut_field(key, chord, recorder == Recorder::Recording(which), p).on_press(move |s: &mut H, tx: &mut Tx| s.send_settings(Event::Record(which), tx));
    let controls = row().gap(8.0).center_y().child(field);
    if chord == default {
        return controls;
    }
    controls.child(push(format!("{key}-reset"), "Reset", p).on_press(move |s: &mut H, tx: &mut Tx| s.change(which.setting(default.to_owned()), tx)))
}

fn general<H: SettingsHost + 'static>(s: &H, recorder: Recorder, p: &Palette, page: El) -> El {
    let prefs = s.prefs();
    let refused = s.hotkey_refused().map(|why| format!("Not working: {why}"));
    let hotkey = setting(
        "Show rymi",
        Some("The hotkey that shows and hides the notes window from any app."),
        refused.as_deref().map(|r| (r, p.danger)),
        shortcut::<H>("hotkey", Chord::Summon, &prefs.hotkey, prefs::DEFAULT_HOTKEY, recorder, p),
        p,
    );
    let delete = setting(
        "Delete note",
        Some("Deletes the open note, or the one picked in the notes list. It asks first."),
        None,
        shortcut::<H>("delete-hotkey", Chord::Delete, &prefs.delete_hotkey, prefs::DEFAULT_DELETE_HOTKEY, recorder, p),
        p,
    );
    let shortcuts = section(Some("Shortcuts"), vec![hotkey, delete], p);

    let notes = s.notes_folder().to_path_buf();
    let notes_shown = s.display_path(&notes);
    let mut buttons = row().gap(8.0).center_y().child(push("notes-show", SHOW_FOLDER, p).on_press(move |s: &mut H, tx: &mut Tx| s.show_folder(&notes, tx)));
    let locked = s.notes_folder_from_env();
    if !locked {
        if prefs.notes_folder.is_some() {
            buttons = buttons.child(push("notes-default", "Use Default", p).on_press(|s: &mut H, tx: &mut Tx| s.change(Setting::NotesFolder(None), tx)));
        }
        buttons = buttons.child(push("notes-change", "Change…", p).on_press(|s: &mut H, tx: &mut Tx| s.pick_notes_folder(tx)));
    }
    let lock_note = locked.then_some(("Set by RYMI_NOTES_DIR", p.orange));
    let data = s.data_folder().to_path_buf();
    let data_shown = s.display_path(&data);
    let folders = section(
        Some("Folders"),
        vec![
            setting("Notes folder", Some(&notes_shown), lock_note, buttons, p),
            setting("Data folder", Some(&data_shown), None, push("data-show", SHOW_FOLDER, p).on_press(move |s: &mut H, tx: &mut Tx| s.show_folder(&data, tx)), p),
        ],
        p,
    );
    page.child(shortcuts)
        .child(folders)
        .child(caption("Notes are plain Markdown files, one per note: any folder works, a synced one included. The data folder keeps the window's state.", p))
        .child(caption("Every setting is also a command: `rymi config` lists them, `rymi set hotkey cmd+alt+n` changes one.", p))
}

fn appearance<H: SettingsHost + 'static>(s: &H, p: &Palette, page: El) -> El {
    let prefs = s.prefs();
    let mut theme = segments(p);
    for (a, label) in [(Appearance::System, "System"), (Appearance::Light, "Light"), (Appearance::Dark, "Dark")] {
        theme = theme.child(segment(format!("theme-{}", a.word()), label, prefs.appearance == a, p).on_press(move |s: &mut H, tx: &mut Tx| s.change(Setting::Theme(a), tx)));
    }
    let mut size = segments(p);
    for t in TextSize::ALL {
        size = size.child(segment(format!("size-{}", t.word()), t.label(), prefs.text_size == t, p).on_press(move |s: &mut H, tx: &mut Tx| s.change(Setting::TextSize(t), tx)));
    }
    let mut counts = segments(p);
    for (shown, label) in [(true, "Show"), (false, "Hide")] {
        counts = counts.child(segment(format!("counts-{label}"), label, prefs.counts == shown, p).on_press(move |s: &mut H, tx: &mut Tx| s.change(Setting::Counts(shown), tx)));
    }
    let look = section(
        None,
        vec![
            setting("Appearance", Some("Rycast Light or Rycast Dark, or whichever the system shows."), None, theme, p),
            setting("Text size", Some("How large notes are drawn."), None, size, p),
            setting("Position and word count", Some("Line, column and words, beside the Vim mode."), None, counts, p),
        ],
        p,
    );
    page.child(look).child(section(Some("Preview"), vec![preview(p)], p))
}

/// A few lines of a note, rendered at the chosen size.
fn preview(p: &Palette) -> El {
    const SAMPLE: &str = "## Groceries\nOat milk, **coffee** and [the good bread](https://example.com).\n- [x] eggs\n- [ ] basil\n";
    col().key("preview").w_full().min_w(0.0).px(18.0).pt(14.0).pb(4.0).child(Markdown::new(SAMPLE).render(&rymi_ui::markdown::style(p)))
}
