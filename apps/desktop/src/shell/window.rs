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
    // Settings, drawn in the notes window (a headless run shows one window).
    ("settings", |s| crate::surfaces::settings::preview(s, rymi_feature_settings::Tab::General)),
    ("settings-appearance", |s| crate::surfaces::settings::preview(s, rymi_feature_settings::Tab::Appearance)),
    ("settings-light", |s| {
        s.core.prefs.appearance = rymi_notes::Appearance::Light;
        crate::surfaces::settings::preview(s, rymi_feature_settings::Tab::Appearance);
    }),
    ("large-text", |s| s.core.prefs.text_size = rymi_notes::TextSize::XLarge),
    // A table with the cursor in it (shown as typed), and off it (drawn as a real table).
    ("table", |s| table(s, "7j")),
    ("table-off", |s| table(s, "")),
    ("table-light", |s| {
        s.core.prefs.appearance = rymi_notes::Appearance::Light;
        table(s, "");
    }),
    // Mermaid diagrams off the cursor (drawn), with the cursor in the first (its source), light.
    ("diagram", |s| load(s, DIAGRAM, "")),
    ("diagram-source", |s| load(s, DIAGRAM, "4j")),
    ("diagram-light", |s| {
        s.core.prefs.appearance = rymi_notes::Appearance::Light;
        load(s, DIAGRAM, "");
    }),
];

const DIAGRAM: &str = "# How a note ships

```mermaid
flowchart LR
  A[Write note] --> B{Ready?}
  B -- yes --> C[Publish]
  B -- no --> D[Keep editing]
  D -. revise .-> A
```

## When an agent edits too

```mermaid
sequenceDiagram
  participant rymi
  participant Disk
  participant Agent
  rymi->>Disk: save note
  Agent->>Disk: edit note
  Disk-->>rymi: changed
  rymi->>rymi: merge both edits
```
";

const TABLE: &str = "# Trip budget

Split three ways, settled on Sunday.

| Item | Who | Cost |
| :--- | :---: | ---: |
| Cabin, 2 nights | Sam | $420.00 |
| **Groceries** | Ana | $86.40 |
| Gas | Lee | $51 |
| Ski passes (`day`) | everyone | $270.00 |

- [ ] Send Lee the [split](https://example.com)
";

/// The scratch note's text swapped for [`TABLE`], then `keys`.
fn table(s: &mut App, keys: &str) {
    load(s, TABLE, keys);
}

/// The scratch note's text swapped for `text`, then `keys`.
fn load(s: &mut App, text: &str, keys: &str) {
    let id = s.core.prefs.active.clone().unwrap_or_default();
    editor::send(s, Event::Load { id, text: text.to_owned() }, None);
    editor::send(s, Event::Keys(rune_vim::Key::parse(keys)), None);
}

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
        // The global hotkey registers on the frame clock (`shell::hotkey`), so Settings can
        // change it while rymi runs.
        let app = app.init(move || App::new(Some(me))).on_key_capture(crate::shell::keys::capture);
        let options = if cfg!(target_os = "macos") {
            WindowOptions::launcher_panel().resizable(true)
        } else {
            WindowOptions::default().borderless(true).transparent(true).resizable(true)
        };
        vec![WindowSpec::from_app("notes", app).options(options)]
    });
}
