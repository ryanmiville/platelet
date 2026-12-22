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
    // The command palette, whole and searching.
    ("palette", |s| crate::surfaces::palette::preview(s, "")),
    ("palette-search", |s| crate::surfaces::palette::preview(s, "dn")),
    ("palette-light", |s| {
        s.core.prefs.appearance = rymi_notes::Appearance::Light;
        crate::surfaces::palette::preview(s, "");
    }),
    ("rename", |s| {
        let ev = rymi_feature_palette::Event::Rename { id: "Welcome to rymi".into(), title: "Welcome to rymi".into() };
        rymi_feature_palette::step(&mut s.palette, ev);
    }),
    // The question before a note is deleted.
    ("delete", |s| s.confirm = rymi_feature_confirm::Phase::Asking { id: "Welcome to rymi".into(), title: "Welcome to rymi".into() }),
    ("light", |s| s.core.prefs.appearance = rymi_notes::Appearance::Light),
    ("dark", |s| s.core.prefs.appearance = rymi_notes::Appearance::Dark),
    // Settings, drawn in the notes window (a headless run shows one window).
    ("settings", |s| crate::surfaces::settings::preview(s, rymi_feature_settings::Tab::General)),
    ("settings-appearance", |s| crate::surfaces::settings::preview(s, rymi_feature_settings::Tab::Appearance)),
    ("settings-light", |s| {
        s.core.prefs.appearance = rymi_notes::Appearance::Light;
        crate::surfaces::settings::preview(s, rymi_feature_settings::Tab::Appearance);
    }),
    // The status line with only the Vim mode.
    ("no-counts", |s| s.core.prefs.counts = false),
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
    // Code blocks coloured by language, the cursor off them, in one, and light.
    ("code", |s| load(s, CODE, "")),
    ("code-cursor", |s| load(s, CODE, "6j")),
    ("code-light", |s| {
        s.core.prefs.appearance = rymi_notes::Appearance::Light;
        load(s, CODE, "");
    }),
    // A picture pasted under a line (the real paste path: saved to attachments/, its line
    // added), the cursor back on the heading so it draws; then with the cursor on its line.
    ("image", |s| image(s, "gg")),
    ("image-cursor", |s| image(s, "k")),
    // A note an agent helped with: its lines carry the agent's name in the margin.
    ("agent", agent),
    ("agent-light", |s| {
        s.core.prefs.appearance = rymi_notes::Appearance::Light;
        agent(s);
    }),
];

const TRIP_MINE: &str = "# Ski trip\n\n- [ ] book the cabin\n- [ ] call Sam about the car\n";
const TRIP: &str = "# Ski trip\n\n- [ ] book the cabin\n- [ ] pack boots and the big tent\n- [ ] call Sam about the car\n- [ ] check the weather\n- [ ] rent chains\n";

/// The ski-trip note: the person wrote it, then Claude added three tasks.
fn agent(s: &mut App) {
    let mut authors = rymi_notes::authors::Authors::default();
    authors.follow("", TRIP_MINE, None);
    authors.follow(TRIP_MINE, TRIP, Some("Claude"));
    let id = s.core.prefs.active.clone().unwrap_or_default();
    editor::send(s, Event::Load { id, text: TRIP.to_owned(), authors }, None);
}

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

const CODE: &str = "# Retry *snippets*

- [x] Back off, then **give up**

```rust
/// Runs `f` until it works, at most `tries` times.
fn retry<T>(tries: u32, f: impl Fn() -> Option<T>) -> Option<T> {
    (0..tries).find_map(|n| {
        sleep(Duration::from_millis(50 << n)); // back off
        f()
    })
}
```

```ts
const res = await fetch(`/notes/${id}`, { method: \"PUT\" });
if (!res.ok) throw new Error(\"not saved\");
```

```sh
rymi new --title Ideas \"# Ideas\" | grep -v '^$'
```

```
no language, no colour: let x = 1;
```
";

const PICTURE_NOTE: &str = "# Moodboard

The colours we liked for the cabin, from Sam's phone:
";

/// A note with a pasted picture (a made-up gradient, 1200×720 px: a Retina screenshot's size),
/// then `keys`.
fn image(s: &mut App, keys: &str) {
    let id = s.core.prefs.active.clone().unwrap_or_default();
    editor::send(s, Event::Load { id, text: PICTURE_NOTE.to_owned(), authors: Default::default() }, None);
    editor::send(s, Event::Keys(rune_vim::Key::parse("G")), None);
    let (w, h) = (1200u32, 720u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            rgba.extend_from_slice(&[(94.0 + 140.0 * fx) as u8, (106.0 + 90.0 * fy) as u8, (210.0 - 90.0 * fx * fy) as u8, 255]);
        }
    }
    let png = rune::encode_png_rgba8(w, h, &rgba).unwrap_or_default();
    editor::send(s, Event::Paste(rymi_feature_editor::Pasted::Png(png)), None);
    editor::send(s, Event::Keys(rune_vim::Key::parse(&format!("oWe'll pick one on Sunday.<Esc>{keys}"))), None);
}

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
    editor::send(s, Event::Load { id, text: text.to_owned(), authors: Default::default() }, None);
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
        let app = app
            .init(move || App::new(Some(me)))
            .on_key_capture(crate::shell::keys::capture)
            // `--settle` waits for the note's pictures to decode (they do so off-thread).
            .settle_ready(std::time::Duration::from_secs(3), |s: &App| s.core.held.borrow().values().all(|(image, _)| image.is_ready()));
        let options = if cfg!(target_os = "macos") {
            WindowOptions::launcher_panel().resizable(true)
        } else {
            WindowOptions::default().borderless(true).transparent(true).resizable(true)
        };
        vec![WindowSpec::from_app("notes", app).options(options)]
    });
}
