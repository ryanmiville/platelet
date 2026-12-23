//! What every domain shares: [`Core`] (the notes, the prefs, the inbox), [`Shell`] (the window's
//! state), the frame clock's [`setup`] and [`poll`], and the palette drawing now.

pub mod config;
pub mod disk;
pub mod hotkey;
pub mod keys;
pub mod notes;
pub mod opens;
pub mod view;
pub mod window;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use rune::{Image, ImageCache, Spring, Tx, Waker};
use rymi_control::transport::Responder;
use rymi_control::Command;
use rymi_notes::journal::Journal;
use rymi_notes::{Appearance, Prefs, Store};
use rymi_platform::Paths;
use rymi_ui::Palette;

use crate::App;

/// What background threads hand the UI thread.
pub enum Msg {
    /// A `rymi <command>` from the control socket, from the agent named (`None`: the person).
    Control(Command, Option<String>, Responder),
    /// The open note's file changed on disk: its text now.
    Disk { id: String, text: String },
}

/// A mailbox the UI thread drains on its frame clock; senders wake the window.
#[derive(Clone, Default)]
pub struct Inbox {
    queue: Arc<Mutex<Vec<Msg>>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl Inbox {
    pub fn send(&self, msg: Msg) {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).push(msg);
        if let Some(w) = self.waker.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            w();
        }
    }

    fn take(&self) -> Vec<Msg> {
        std::mem::take(&mut *self.queue.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn set_waker(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }
}

/// The notes and what the app and the CLI share.
pub struct Core {
    pub paths: Paths,
    pub store: Store,
    /// What rymi keeps beside the notes: texts by version, line authors, agents' last edits.
    pub journal: Journal,
    /// The file the disk watcher follows (the open note's).
    pub watching: disk::Watching,
    /// The note showing and the appearance (`<data>/prefs.json`).
    pub prefs: Prefs,
    pub inbox: Inbox,
    /// Decodes notes' pictures off the UI thread (made with the frame clock's waker).
    pub images: Option<ImageCache>,
    /// The pictures drawn lately, held so the cache keeps them while the note redraws, and
    /// whether each was decoded when last drawn (one that has decoded since needs a redraw).
    /// Interior mutability: the view asks for them while it draws, which only borrows the app.
    pub held: RefCell<HashMap<PathBuf, (Image, bool)>>,
}

impl Core {
    pub fn load() -> Core {
        let paths = Paths::resolve();
        let prefs = Prefs::load(&paths.data);
        let paths = paths.with_notes_folder(prefs.notes_folder.as_deref());
        let store = Store::open(&paths.notes);
        let journal = Journal::open(&paths.data);
        Core { paths, store, journal, watching: disk::Watching::default(), prefs, inbox: Inbox::default(), images: None, held: RefCell::default() }
    }

    /// Saves the prefs if they changed.
    pub fn set_prefs(&mut self, prefs: Prefs) {
        if prefs == self.prefs {
            return;
        }
        self.prefs = prefs;
        if let Err(e) = self.prefs.save(&self.paths.data) {
            eprintln!("rymi: {e}");
        }
    }
}

/// The window: hidden until summoned, or showing. An explicit state machine: [`window_step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Shown,
    Hidden,
}

impl Default for Window {
    /// How the window starts (`shell::window::run`): a macOS launcher panel waits hidden for the
    /// first summon, so that summon must show it; elsewhere it opens at launch.
    fn default() -> Self {
        if cfg!(target_os = "macos") { Window::Hidden } else { Window::Shown }
    }
}

pub enum WindowEvent {
    Show,
    Hide,
    Toggle,
}

#[derive(Debug, PartialEq, Eq)]
pub enum WindowEffect {
    Show,
    Hide,
}

/// The window's one transition function.
pub fn window_step(w: &mut Window, ev: WindowEvent) -> Option<WindowEffect> {
    let (next, fx) = match (*w, ev) {
        (Window::Hidden, WindowEvent::Show | WindowEvent::Toggle) => (Window::Shown, Some(WindowEffect::Show)),
        // Showing again brings it forward (it may be behind another app).
        (Window::Shown, WindowEvent::Show) => (Window::Shown, Some(WindowEffect::Show)),
        (Window::Shown, WindowEvent::Hide | WindowEvent::Toggle) => (Window::Hidden, Some(WindowEffect::Hide)),
        (Window::Hidden, WindowEvent::Hide) => (Window::Hidden, None),
    };
    *w = next;
    fx
}

#[derive(Default)]
pub struct Shell {
    pub window: Window,
    /// What the system's appearance was at the last frame (the view sees it).
    pub system_dark: Cell<bool>,
    /// The appearance the editor's cursor was last coloured for.
    pub styled_dark: Cell<bool>,
    /// The global hotkey's registration.
    pub hotkey: hotkey::Hotkey,
    /// The text the margin's names were last placed for, and how many more frames to place them.
    pub names_placed: (String, u8),
    /// Why the last change in Settings failed, shown on its page.
    pub settings_error: Option<String>,
}

/// Whether rymi draws dark now.
pub fn dark(s: &App) -> bool {
    match s.core.prefs.appearance {
        Appearance::System => s.shell.system_dark.get(),
        Appearance::Light => false,
        Appearance::Dark => true,
    }
}

/// The palette drawing now: Rycast Dark or Rycast Light.
pub fn palette(s: &App) -> Palette {
    Palette::base(dark(s))
}

/// The switcher's or the palette's pick moved to the row `key`: in view and highlighted at once,
/// so a held arrow never outruns it (Rune would fade the highlight and glide the scroll).
pub fn pick_moved(key: String, tx: &mut Tx) {
    tx.instant();
    tx.color_motion(Spring::NONE);
    tx.scroll_into_view(key);
}

/// Gives the keyboard to what's on top: the switcher or the palette while open, else the note.
pub fn focus(s: &mut App, tx: &mut Tx) {
    if s.switcher.is_open() {
        tx.focus_when_shown(rymi_feature_switcher::QUERY_KEY, false);
    } else if s.palette.is_open() {
        tx.focus_when_shown(rymi_feature_palette::QUERY_KEY, false);
    } else if s.editor.doc().is_some() {
        crate::surfaces::editor::send(s, rymi_feature_editor::Event::Summoned, Some(tx));
    } else {
        tx.blur();
    }
}

/// Shows, hides or toggles the window.
pub fn window(s: &mut App, ev: WindowEvent, tx: &mut Tx) {
    let Some(fx) = window_step(&mut s.shell.window, ev) else { return };
    match fx {
        WindowEffect::Show => {
            // A fresh look at the folder: another editor may have changed the note.
            notes::refresh(s, Some(tx));
            // Ready to type, whatever had focus before: the note loaded at launch couldn't take it
            // (there was no `tx` yet).
            focus(s, tx);
            if let Some(me) = &s.me {
                me.show();
                me.focus();
            }
        }
        WindowEffect::Hide => {
            if let Some(me) = &s.me {
                me.hide();
            }
        }
    }
}

/// Runs once, with the frame clock's waker: commands can reach the UI thread from now on.
pub fn setup(s: &mut App, waker: Waker) {
    s.core.inbox.set_waker(waker.clone());
    s.core.images = Some(ImageCache::new(waker));
    disk::start(&s.core.watching, &s.core.inbox);
    crate::control::window_ready(&s.core.inbox);
}

/// The frame clock: drains the inbox, saves what was typed, and keeps the editor's colours with
/// the appearance. Returns whether to redraw.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let mut redraw = hotkey::poll(s);
    for msg in s.core.inbox.take() {
        redraw = true;
        match msg {
            Msg::Control(command, by, responder) => {
                let reply = crate::control::answer(s, command, by.as_deref(), tx);
                responder.respond(reply);
            }
            Msg::Disk { id, text } => notes::outside(s, &id, text, tx),
        }
    }
    crate::surfaces::editor::send(s, rymi_feature_editor::Event::Typed, Some(tx));
    disk::follow(s);
    crate::surfaces::editor::place_names(s, tx);
    // The yank flash: redraw while it shows, and once more to clear it.
    redraw |= s.editor.flash.is_lit();
    crate::surfaces::editor::send(s, rymi_feature_editor::Event::Frame(now), Some(tx));
    redraw |= s.editor.flash.is_lit();
    crate::surfaces::switcher::send(s, rymi_feature_switcher::Event::Typed, tx);
    crate::surfaces::palette::send(s, rymi_feature_palette::Event::Typed, tx);
    // A picture decoded off-thread woke the clock: draw it.
    redraw |= s.core.held.borrow().values().any(|(image, drawn)| !drawn && image.is_ready());
    let d = dark(s);
    if s.shell.styled_dark.get() != d {
        s.shell.styled_dark.set(d);
        crate::surfaces::editor::send(s, rymi_feature_editor::Event::Restyle(Box::new(Palette::base(d))), Some(tx));
        redraw = true;
    }
    redraw
}
