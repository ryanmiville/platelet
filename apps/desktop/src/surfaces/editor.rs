//! The editor feature's adapter: `EditorHost` for the app, and its effects run (saving through
//! `rymi-notes`, focus).

use std::path::PathBuf;

use rune::Tx;
use rune_vim::VimField;
use rymi_feature_editor::{Editor, EditorHost, Effect, Event, FIELD_KEY, Pasted, step};
use rymi_notes::attach;
use rymi_ui::Palette;

use crate::App;

impl EditorHost for App {
    fn editor(&self) -> &Editor {
        &self.editor
    }
    fn editor_mut(&mut self) -> &mut Editor {
        &mut self.editor
    }
    fn palette(&self) -> Palette {
        crate::shell::palette(self)
    }
    fn counts(&self) -> bool {
        self.core.prefs.counts
    }
    fn send_editor(&mut self, ev: Event, tx: &mut Tx) {
        send(self, ev, Some(tx));
    }
    fn picture(&self, src: &str) -> Option<rune::Image> {
        let path = picture_path(self, src)?;
        let cache = self.core.images.as_ref()?;
        let mut held = self.core.held.borrow_mut();
        if held.len() > HELD_LIMIT {
            held.clear();
        }
        // Downsampled to the window's width at 2x, so a 12 MP photo costs a screen's worth.
        let (image, drawn) = held.entry(path).or_insert_with_key(|p| (cache.file_scaled(p, rymi_ui::metrics::WINDOW.0, 2.0), false));
        *drawn = image.is_ready();
        Some(image.clone())
    }
}

/// The most pictures held between frames.
const HELD_LIMIT: usize = 64;

/// The file an image line's source names: a path from the note's folder (the notes folder, or a
/// Markdown file's own), or absolute, or `file://`. URLs aren't fetched.
fn picture_path(s: &App, src: &str) -> Option<PathBuf> {
    let src = src.strip_prefix("file://").unwrap_or(src);
    if src.contains("://") {
        return None;
    }
    let src = src.replace("%20", " ");
    let path = PathBuf::from(&src);
    let folder = s.editor.doc().map_or_else(|| s.core.store.dir().to_path_buf(), |d| s.core.store.folder(&d.id));
    let path = if path.is_absolute() { path } else { folder.join(path) };
    attach::image_ext(&path).map(|_| path)
}

/// Saves pasted pictures into `attachments/` beside the open note: their paths from its folder.
fn attach(s: &App, pasted: Pasted) -> Vec<String> {
    let store = &s.core.store;
    let id = s.editor.doc().map(|d| d.id.clone()).unwrap_or_default();
    let saved = match pasted {
        Pasted::Png(png) => vec![store.attach(&id, &attach::pasted_name(rymi_platform::wall_ms(), "png"), &png)],
        Pasted::Files(files) => files.iter().map(|f| store.attach_file(&id, f)).collect(),
    };
    saved.into_iter().filter_map(|r| r.map_err(|e| eprintln!("rymi: {e}")).ok()).collect()
}

/// Reads where the runs of agents' lines start, for their names in the margin, when the names
/// or the text changed. The reads see the layout last drawn, which a change in this frame isn't
/// in yet: they run again on the next two frames.
pub fn place_names(s: &mut App, tx: &mut Tx) {
    let changed = rymi_feature_editor::mark_names(&mut s.editor);
    let text = s.editor.text();
    let key = rymi_notes::merge::version(text);
    if changed || s.shell.names_placed.0 != key {
        s.shell.names_placed = (key, 2);
    }
    if s.editor.names.is_empty() || s.shell.names_placed.1 == 0 {
        return;
    }
    s.shell.names_placed.1 -= 1;
    tx.wake_after(std::time::Duration::from_millis(16));
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let top = std::rc::Rc::new(std::cell::Cell::new(None));
    let top2 = top.clone();
    tx.read_layout(FIELD_KEY, move |_: &mut App, rect, _| top2.set(rect.map(|r| r[1])));
    for (i, n) in s.editor.names.iter().enumerate() {
        let Some(&byte) = starts.get(n.lines.start) else { continue };
        let top = top.clone();
        // Reads run in order: the field's own has landed by now.
        tx.text_line(FIELD_KEY, byte, move |s: &mut App, line, _| {
            let (Some(line), Some(top)) = (line, top.get()) else { return };
            if let Some(n) = s.editor.names.get_mut(i) {
                n.y = Some(line.rect[1] - top);
            }
        });
    }
}

/// Steps the editor and runs its effects. Without a `tx` (at launch, in a scene) there is no focus
/// to move: `Event::Summoned` asks for it when the window shows. While the switcher or the palette is open it
/// keeps the keyboard, whatever the note behind it does (deleting the open note loads another);
/// closing it gives focus back.
pub fn send(s: &mut App, ev: Event, mut tx: Option<&mut Tx>) {
    for fx in step(&mut s.editor, ev) {
        match fx {
            Effect::Save { id, text } => {
                if let Err(e) = s.core.store.write(&id, &text) {
                    eprintln!("rymi: {e}");
                }
                s.core.journal.set_authors(&id, &text, &s.editor.authors);
            }
            Effect::Feed(keys) => {
                match tx.as_deref_mut() {
                    Some(tx) => VimField::feed_in_view(s, &keys, FIELD_KEY, |s: &mut App| &mut s.editor.field, tx),
                    None => {
                        s.editor.field.feed(&keys);
                    }
                }
                send(s, Event::Typed, tx.as_deref_mut());
            }
            Effect::Focus(_) | Effect::Blur if s.switcher.is_open() || s.palette.is_open() => {}
            Effect::Focus(key) => {
                if let Some(tx) = tx.as_deref_mut() {
                    tx.focus_when_shown(key, false);
                }
            }
            Effect::OpenLink(url) => {
                if let Some(tx) = tx.as_deref_mut() {
                    crate::shell::opens::url(tx, &url);
                }
            }
            Effect::Attach(pasted) => {
                let paths = attach(s, pasted);
                send(s, Event::Attached(paths), tx.as_deref_mut());
            }
            Effect::Animate => {
                if let Some(tx) = tx.as_deref_mut() {
                    tx.wake_after(std::time::Duration::ZERO);
                }
            }
            Effect::Blur => {
                if let Some(tx) = tx.as_deref_mut() {
                    tx.blur();
                }
            }
        }
    }
}
