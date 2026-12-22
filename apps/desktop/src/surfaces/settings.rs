//! The Settings feature's adapter: `SettingsHost` for the app, its effects run (opening the
//! window, applying a setting through `shell::config`, the same code `rymi set` runs), and the
//! window itself. After Rycast's `apps/desktop/src/surfaces/settings.rs`.

use std::path::Path;

use rune::{FileDialogOptions, SharedWindowSpec, Tx};
use rymi_feature_settings::{Chord, Effect, Event, Phase, SettingsHost, Surface, Tab, step};
use rymi_notes::{Prefs, Setting};
use rymi_ui::{Palette, form, metrics};

use crate::App;

impl SettingsHost for App {
    fn settings(&self) -> &Phase {
        &self.settings
    }
    fn palette(&self, system_dark: bool) -> Palette {
        self.shell.system_dark.set(system_dark);
        // The preview draws at the chosen size even if the notes window hasn't drawn since.
        rymi_ui::text_scale::set(self.core.prefs.text_size.scale());
        crate::shell::palette(self)
    }
    fn prefs(&self) -> &Prefs {
        &self.core.prefs
    }
    fn notes_folder(&self) -> &Path {
        self.core.store.dir()
    }
    fn data_folder(&self) -> &Path {
        &self.core.paths.data
    }
    fn notes_folder_from_env(&self) -> bool {
        self.core.paths.notes_from_env
    }
    fn display_path(&self, path: &Path) -> String {
        form::tilde(path, rymi_platform::home_dir().as_deref())
    }
    fn hotkey_refused(&self) -> Option<&str> {
        crate::shell::hotkey::refused(self)
    }
    fn send_settings(&mut self, ev: Event, tx: &mut Tx) {
        send(self, ev, Some(tx));
    }
    fn change(&mut self, setting: Setting, tx: &mut Tx) {
        let reply = crate::shell::config::set(self, setting, tx);
        self.shell.settings_error = match reply {
            rymi_control::Reply::Error { message, .. } => Some(message),
            _ => None,
        };
    }
    fn settings_error(&self) -> Option<&str> {
        self.shell.settings_error.as_deref()
    }
    fn show_folder(&mut self, path: &Path, tx: &mut Tx) {
        crate::shell::opens::folder(tx, path);
    }
    fn pick_notes_folder(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Choose a Notes Folder".into(), directory: Some(self.core.store.dir().to_path_buf()), ..Default::default() };
        tx.open_folder(options, |s: &mut App, result, tx| match result {
            Ok(Some(dir)) => s.change(Setting::NotesFolder(Some(dir)), tx),
            Ok(None) => {}
            Err(e) => s.shell.settings_error = Some(format!("Can't choose a folder: {e}")),
        });
    }
}

/// Steps Settings and runs its effects. Without a `tx` (a scene) only the state changes.
pub fn send(s: &mut App, ev: Event, tx: Option<&mut Tx>) {
    if matches!(ev, Event::Open { .. } | Event::Go(_)) {
        s.shell.settings_error = None;
    }
    let fx = step(&mut s.settings, ev);
    let Some(tx) = tx else { return };
    for effect in fx {
        match effect {
            Effect::OpenWindow => open_window(s, tx),
            Effect::FocusWindow => tx.focus_window("settings"),
            Effect::Set(setting) => s.change(setting, tx),
        }
    }
}

/// ⌘, and `rymi settings`: Settings in its own window, on `tab`.
pub fn open(s: &mut App, tab: Option<Tab>, tx: &mut Tx) {
    send(s, Event::Open { tab, surface: Surface::Window }, Some(tx));
}

/// The palette's Change … Hotkey: Settings, already listening for the new chord.
pub fn record(s: &mut App, which: Chord, tx: &mut Tx) {
    open(s, Some(Tab::General), tx);
    send(s, Event::Record(which), Some(tx));
}

/// For `--snap --scene settings`: Settings drawn in the notes window.
pub fn preview(s: &mut App, tab: Tab) {
    send(s, Event::Open { tab: Some(tab), surface: Surface::InPanel }, None);
}

/// Whether the notes window draws Settings instead (headless scenes only).
pub fn in_panel(s: &App) -> bool {
    matches!(s.settings, Phase::Open { surface: Surface::InPanel, .. })
}

fn open_window(s: &mut App, tx: &mut Tx) {
    dock_icon(s, true);
    let spec = SharedWindowSpec::new("settings", "rymi Settings", metrics::SETTINGS, rymi_feature_settings::view::<App>)
        .min_size((620.0, 400.0))
        .centered()
        // System Settings' shape, as Rycast's: the content runs under a transparent titlebar,
        // the traffic lights sit inside the floating sidebar, and the toolbar drags the window.
        .chrome(rune::Chrome { full_size_content: true, traffic_lights: Some(form::TRAFFIC_LIGHTS), drag_regions: true })
        .on_key_capture(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| rymi_feature_settings::on_key(s, ev, tx))
        .on_close(|s: &mut App, tx: &mut Tx| {
            send(s, Event::Closed, Some(tx));
            dock_icon(s, false);
        })
        // The notes window is a non-activating panel on macOS: focusing the new window activates
        // the app, so it paints and takes keys at once (Rycast's `surfaces/settings.rs`).
        .on_created(|handle| handle.focus());
    tx.open_shared_window(spec);
}

/// While Settings is open rymi is a regular app (a Dock icon, ⌘⇥), as Rycast's Settings makes
/// Rycast. macOS only; Rune does nothing elsewhere.
fn dock_icon(s: &App, visible: bool) {
    if let Some(me) = &s.me {
        me.set_dock_icon(visible);
    }
}
