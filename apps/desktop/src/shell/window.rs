//! The notes window: a borderless, rounded panel in Rycast's look, and the headless scenes for
//! looking at it (`rymi --snap out.png --scene edit`).

use rune::{App as RuneApp, AppSpec, WindowOptions, WindowSpec};
use rymi_feature_editor::Event;
use rymi_ui::metrics;

use crate::App;
use crate::surfaces::editor;

type Scene = (&'static str, fn(&mut App));

/// Ways to look at the app headless. Each starts from the notes in `RYMI_HOME`.
const SCENES: &[Scene] = &[
    // The welcome note, the cursor on its first line.
    ("note", |_| {}),
    // The cursor on a task: its line shows its source, ↵ checks it.
    ("task", |s| editor::send(s, Event::Keys(rune_vim::Key::parse("13j")), None)),
    // Typing: Insert mode, half a line in.
    ("insert", |s| editor::send(s, Event::Keys(rune_vim::Key::parse("jjA and more")), None)),
    // A Visual Line selection over three lines.
    ("visual", |s| editor::send(s, Event::Keys(rune_vim::Key::parse("jjVjj")), None)),
    ("switcher", |s| {
        let fx = rymi_feature_switcher::step(&mut s.switcher, rymi_feature_switcher::Event::Open { query: String::new() });
        crate::surfaces::switcher::run_headless(s, fx);
    }),
    ("light", |s| s.core.prefs.appearance = rymi_notes::Appearance::Light),
    ("dark", |s| s.core.prefs.appearance = rymi_notes::Appearance::Dark),
];

pub fn run() {
    rune::run_windows(|_displays| {
        let spec = AppSpec::<App> {
            scenes: SCENES,
            setup: Some(crate::shell::setup),
            poll: Some(crate::shell::poll),
            on_key: Some(crate::shell::keys::unhandled),
            min_size: Some((420.0, 360.0)),
            ..AppSpec::new("rymi", metrics::WINDOW, || App::new(None), crate::shell::view::view)
        };
        let app = RuneApp::new(spec);
        let me = app.handle();
        // The hotkey that summons the window from anywhere (`hotkey` in prefs.json).
        let hotkey = rymi_notes::Prefs::load(&rymi_platform::Paths::resolve().data).hotkey;
        let app = app
            .init(move || App::new(Some(me)))
            .on_key_capture(crate::shell::keys::capture)
            .global_shortcut_named(&hotkey, "rymi.toggle", "Show or hide rymi", |s: &mut App, tx| crate::shell::window(s, crate::shell::WindowEvent::Toggle, tx));
        let options = if cfg!(target_os = "macos") {
            WindowOptions::launcher_panel().resizable(true)
        } else {
            WindowOptions::default().borderless(true).transparent(true).resizable(true)
        };
        vec![WindowSpec::from_app("notes", app).options(options)]
    });
}
