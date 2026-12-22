//! The note in the window: one editor that is also the rendered note, like Obsidian's Live
//! Preview. The note's Markdown source sits in a Vim field (`rune-vim`'s `VimField`), and
//! [`rymi_notes::live`] decides how it draws: the cursor's line as source with its syntax dimmed,
//! every other line rendered (headings, bold, links, bullets, checkboxes, code blocks). Tinycast
//! renders in place with the caret's line raw too (`Tinycast/Features/Notes/UI/NoteEditorView.swift`).
//! Because the text never changes to draw it, Vim's motions work on the plain Markdown.
//!
//! An explicit state machine ([`Phase`], [`Event`], [`Effect`], [`step`]): the app runs the
//! effects (saving, focus, opening a link) through its [`EditorHost`].

#![forbid(unsafe_code)]

mod flash;
mod view;

use rune::{Block, Mark, MarkRange, TextEdit};
use rune_vim::{Key, Look, Mode, Vim, VimField};
use rymi_notes::authors::Authors;
use rymi_notes::live::{self, Line, Style};
use rymi_notes::merge::Splice;
use rymi_notes::{NoteId, edit, title};
use rymi_ui::Palette;

pub use flash::Flash;
pub use view::{body, status};

/// The note showing, as last saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub id: NoteId,
    /// What the header shows (the id, or an unnamed note's first line).
    pub title: String,
    /// The text on disk: the editor's text differing from it means a save is due.
    pub saved: String,
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// No notes at all.
    Empty,
    /// The note, in the live-preview editor.
    Open(Doc),
}

pub enum Event {
    /// Show this note, whose lines `authors` wrote.
    Load { id: NoteId, text: String, authors: Authors },
    /// Another program changed the open note (an agent, another editor): these changes to the
    /// text as typed, by the agent `by` (`None`: someone else). They land as edits, so the
    /// cursor stays with its text, and they are one undo step.
    Outside { splices: Vec<Splice>, by: Option<String> },
    /// There is no note to show.
    Clear,
    /// The window was summoned: the note takes the keyboard.
    Summoned,
    /// Vim keys from outside (`rymi keys`), through the user's mappings as if typed.
    Keys(Vec<Key>),
    /// Start typing at the cursor (a new note), whatever `i` is mapped to.
    Insert,
    /// The note's file was renamed: the same text, cursor and undo history under a new name.
    Renamed { id: NoteId },
    /// A command from the palette, whatever its keys are mapped to.
    Command(Command),
    /// ↵ in Normal mode on a task or a link ([`Editor::target`]): check the box, or open it.
    Activate,
    /// Input reached the editor (the frame's poll): save what changed.
    Typed,
    /// A frame at this time on the app's clock: flash a new yank, or step the flash showing.
    Frame(f64),
    /// The palette changed: the cursor, selection and dimmed syntax follow it.
    Restyle(Box<Palette>),
    /// ⌘V with pictures on the clipboard (an image, or image files): save them beside the note.
    Paste(Pasted),
    /// The pasted pictures are saved, at these paths from the notes folder: their image lines go
    /// under the cursor's line.
    Attached(Vec<String>),
}

/// What the palette runs in the editor: Vim's own keys, from any mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// `/`: search the note.
    Find,
    Undo,
    Redo,
}

impl Command {
    fn keys(self) -> &'static str {
        match self {
            Command::Find => "<Esc>/",
            Command::Undo => "<Esc>u",
            Command::Redo => "<Esc><C-r>",
        }
    }
}

/// Pictures from the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pasted {
    /// An image (a screenshot, a copied picture), as PNG.
    Png(Vec<u8>),
    /// Image files (copied in a file manager).
    Files(Vec<std::path::PathBuf>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Save { id: NoteId, text: String },
    /// Feed the field these keys (`VimField::feed`: some need the layout), then send
    /// [`Event::Typed`].
    Feed(Vec<Key>),
    /// Move keyboard focus to the element with this key.
    Focus(&'static str),
    Blur,
    /// Send [`Event::Frame`] on the next frame (the flash is showing).
    Animate,
    OpenLink(String),
    /// Save the pictures into the notes folder, then send [`Event::Attached`].
    Attach(Pasted),
}

/// What ↵ does on the cursor's line, in Normal mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The task box whose `[` is at this offset, and whether it is checked.
    Task { offset: usize, done: bool },
    Link(String),
}

/// The editor's key, for focus.
pub const FIELD_KEY: &str = "editor";
/// The key of the page that scrolls it.
pub const PAGE_KEY: &str = "note";

pub struct Editor {
    pub phase: Phase,
    /// The buffer, its cursor, mode, registers and undo history.
    pub field: VimField,
    /// The flash over what was just yanked.
    pub flash: Flash,
    /// Who wrote each line of the text last saved (agents, by name).
    pub authors: Authors,
    /// The agents' names in the margin, beside the runs of lines each wrote.
    pub names: Vec<Name>,
}

/// An agent's name beside the lines it wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub name: String,
    /// The run's lines.
    pub lines: std::ops::Range<usize>,
    /// Where the run's first line is, from the field's top, once laid out.
    pub y: Option<f32>,
}

impl Default for Editor {
    fn default() -> Self {
        Editor { phase: Phase::Empty, field: field(&Palette::base(true)), flash: Flash::default(), authors: Authors::default(), names: Vec::new() }
    }
}

impl Editor {
    pub fn doc(&self) -> Option<&Doc> {
        match &self.phase {
            Phase::Empty => None,
            Phase::Open(d) => Some(d),
        }
    }

    /// The text showing (what's in the buffer).
    pub fn text(&self) -> &str {
        self.field.text()
    }

    pub fn words(&self) -> usize {
        edit::word_count(self.field.text())
    }

    /// What ↵ would do: in Normal mode with no keys pending, on a task's line or a link.
    pub fn target(&self) -> Option<Target> {
        let vim = self.field.vim();
        if self.doc().is_none() || vim.mode() != Mode::Normal || !vim.pending().is_empty() {
            return None;
        }
        let text = vim.text();
        let line = vim.line_col().0;
        if let Some(t) = edit::tasks(text).into_iter().find(|t| live::line_of(text, t.offset) == line) {
            return Some(Target::Task { offset: t.offset, done: t.done });
        }
        live::link_at(text, vim.cursor()).map(Target::Link)
    }
}

/// Brings the names in the margin up to the line authors: one per run of lines an agent wrote,
/// keeping where a run's first line was laid out while it starts on the same line. Returns
/// whether they changed (their places need reading again).
pub fn mark_names(e: &mut Editor) -> bool {
    let runs = e.authors.runs(e.field.text());
    let names: Vec<Name> = runs
        .into_iter()
        .map(|r| {
            let y = e.names.iter().find(|n| n.lines.start == r.lines.start && n.name == r.name).and_then(|n| n.y);
            Name { name: r.name, lines: r.lines, y }
        })
        .collect();
    let changed = names != e.names;
    e.names = names;
    changed
}

/// The one transition function.
pub fn step(e: &mut Editor, ev: Event) -> Vec<Effect> {
    // Read while the phase is still in place.
    let target = if matches!(ev, Event::Activate) { e.target() } else { None };
    let phase = std::mem::replace(&mut e.phase, Phase::Empty);
    let (phase, effects) = match (phase, ev) {
        (_, Event::Load { id, text, authors }) => {
            let doc = Doc { title: title::display(&id, &text), id, saved: text.clone() };
            e.authors = authors;
            e.field.set_text(text);
            (Phase::Open(doc), vec![Effect::Focus(FIELD_KEY)])
        }
        (_, Event::Clear) => {
            e.authors = Authors::default();
            e.field.set_text("");
            (Phase::Empty, vec![Effect::Blur])
        }
        (Phase::Empty, Event::Summoned | Event::Outside { .. } | Event::Renamed { .. } | Event::Command(_) | Event::Keys(_) | Event::Insert | Event::Activate | Event::Typed | Event::Paste(_) | Event::Attached(_)) => (Phase::Empty, vec![]),
        (Phase::Open(mut doc), Event::Renamed { id }) => {
            doc.title = title::display(&id, &doc.saved);
            doc.id = id;
            (Phase::Open(doc), vec![])
        }
        (Phase::Open(doc), Event::Command(c)) => {
            for k in Key::parse(c.keys()) {
                e.field.vim_mut().feed_builtin(k);
            }
            // No more keys: the feed draws the change and scrolls to the cursor.
            (Phase::Open(doc), vec![Effect::Feed(vec![]), Effect::Focus(FIELD_KEY)])
        }
        (Phase::Open(doc), Event::Outside { splices, by }) => {
            // What was typed is the person's, before the change lands on it.
            let (doc, mut fx) = saved(e, doc, None);
            let edits: Vec<_> = splices.into_iter().map(|s| (s.range(), s.ins)).collect();
            e.field.apply_outside(&edits);
            let (doc, more) = saved(e, doc, by.as_deref());
            fx.extend(more);
            (Phase::Open(doc), fx)
        }
        (Phase::Open(doc), Event::Summoned) => (Phase::Open(doc), vec![Effect::Focus(FIELD_KEY)]),
        (Phase::Open(doc), Event::Paste(p)) => (Phase::Open(doc), vec![Effect::Attach(p)]),
        (Phase::Open(doc), Event::Attached(paths)) => {
            insert_pictures(&mut e.field, &paths);
            let (doc, mut fx) = saved(e, doc, None);
            fx.push(Effect::Focus(FIELD_KEY));
            (Phase::Open(doc), fx)
        }
        (Phase::Open(doc), Event::Keys(keys)) => {
            (Phase::Open(doc), vec![Effect::Feed(keys), Effect::Focus(FIELD_KEY)])
        }
        (Phase::Open(doc), Event::Insert) => {
            if !e.field.mode().is_typing() {
                e.field.vim_mut().feed_builtin(Key::Char('i'));
                e.field.sync();
            }
            (Phase::Open(doc), vec![Effect::Focus(FIELD_KEY)])
        }
        (Phase::Open(doc), Event::Activate) => match target {
            Some(Target::Task { offset, done }) => {
                let cursor = e.field.vim().cursor();
                let mut text = e.field.text().to_owned();
                if edit::set_task_at(&mut text, offset, !done) {
                    e.field.set_text(text);
                    e.field.vim_mut().set_cursor(cursor);
                    e.field.sync();
                }
                let (doc, fx) = saved(e, doc, None);
                (Phase::Open(doc), fx)
            }
            Some(Target::Link(url)) => (Phase::Open(doc), vec![Effect::OpenLink(url)]),
            None => (Phase::Open(doc), vec![]),
        },
        (Phase::Open(doc), Event::Typed) => {
            let (doc, fx) = saved(e, doc, None);
            (Phase::Open(doc), fx)
        }
        (phase, Event::Frame(now)) => {
            flash::step(&mut e.flash, e.field.vim().yanked(), now);
            (phase, if e.flash.is_lit() { vec![Effect::Animate] } else { vec![] })
        }
        (phase, Event::Restyle(p)) => {
            let old = std::mem::replace(&mut e.field, VimField::new(""));
            e.field = old.with_look(look(&p)).with_decorate(decorator(&p));
            (phase, vec![])
        }
    };
    e.phase = phase;
    effects
}

/// The image lines for `paths` on their own lines: in place of the cursor's line when it is
/// blank, else under it. The cursor goes to the last one (in Insert mode, to a new line after
/// it, to keep typing).
fn insert_pictures(field: &mut VimField, paths: &[String]) {
    if paths.is_empty() {
        return;
    }
    let lines = paths.iter().map(|p| rymi_notes::attach::line(p)).collect::<Vec<_>>().join("\n");
    let mut text = field.text().to_owned();
    let c = field.vim().cursor().min(text.len());
    let start = text[..c].rfind('\n').map_or(0, |i| i + 1);
    let end = text[c..].find('\n').map_or(text.len(), |i| c + i);
    let (at, block) = if text[start..end].trim().is_empty() { (start, lines) } else { (end, format!("\n{lines}")) };
    let typing = field.vim().mode().is_typing();
    let replace = if at == start { start..end } else { end..end };
    let block = if typing { format!("{block}\n") } else { block };
    text.replace_range(replace, &block);
    let after = at + block.len();
    let cursor = if typing { after } else { text[..after].rfind('\n').map_or(0, |i| i + 1).max(at) };
    field.set_text(text);
    field.vim_mut().set_cursor(cursor);
    field.sync();
}

/// `doc` brought up to the buffer, whose change since is `by`'s (`None`: the person's): a save
/// when they differ.
fn saved(e: &mut Editor, mut doc: Doc, by: Option<&str>) -> (Doc, Vec<Effect>) {
    if e.field.text() == doc.saved {
        return (doc, vec![]);
    }
    e.authors.follow(&doc.saved, e.field.text(), by);
    doc.saved = e.field.text().to_owned();
    doc.title = title::display(&doc.id, &doc.saved);
    let fx = vec![Effect::Save { id: doc.id.clone(), text: doc.saved.clone() }];
    (doc, fx)
}

fn field(p: &Palette) -> VimField {
    // Searches ignore case until a capital is typed, as in most editors' find.
    let mut f = VimField::new("").with_look(look(p)).with_decorate(decorator(p)).with_viewport(PAGE_KEY, [view::EDGE, view::EDGE]);
    let options = &mut f.vim_mut().options;
    (options.ignorecase, options.smartcase) = (true, true);
    f
}

/// The Vim cursor and selection in the palette's accent (the block covers the char under the cursor).
pub fn look(p: &Palette) -> Look {
    Look { block: p.accent.alpha(0.6), selection: p.accent.alpha(0.3) }
}

/// The live preview: [`live::live`]'s ranges as the field's concealed text, replacements, marks
/// and line blocks.
fn decorator(p: &Palette) -> impl Fn(&mut TextEdit, &Vim) + 'static {
    // Text colours are `#rrggbb` (`hex()` adds the alpha).
    let ink = |c: rune::Color| Mark::Color(c.hex()[..7].to_owned());
    let (dim, done, marker) = (ink(p.tertiary_text), ink(p.secondary_text), ink(p.accent));
    move |edit: &mut TextEdit, vim: &Vim| {
        let l = live::live(vim.text(), vim.line_col().0);
        if !edit.allows_mark(&dim) {
            *edit = std::mem::take(edit).allow_color(true);
        }
        let blocks = l
            .lines
            .iter()
            .map(|line| match *line {
                Line::Text => Block::Paragraph,
                Line::Heading(n) => Block::Heading(n),
                Line::Quote => Block::Quote,
                Line::Code => Block::Code,
            })
            .collect();
        let mut marks = Vec::with_capacity(l.styles.len());
        for (r, s) in l.styles {
            let mark = match s {
                Style::Bold => Mark::Bold,
                Style::Italic => Mark::Italic,
                Style::Strike => Mark::Strike,
                Style::Code => Mark::Code,
                Style::Link(url) => Mark::Link(url),
                Style::Dim => dim.clone(),
                Style::Marker => marker.clone(),
                Style::Done => {
                    marks.push(MarkRange::new(r.clone(), Mark::Strike));
                    done.clone()
                }
            };
            marks.push(MarkRange::new(r, mark));
        }
        edit.set_concealed(l.hidden);
        edit.set_replacements(l.shown_as);
        edit.set_blocks(blocks);
        edit.set_marks(marks);
    }
}

/// The Vim mode's name, as Vim's status line writes it.
pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Normal => "NORMAL",
        Mode::Insert => "INSERT",
        Mode::Replace => "REPLACE",
        Mode::Visual => "VISUAL",
        Mode::VisualLine => "V-LINE",
    }
}

/// What the editor needs from the app: its state, the palette, and somewhere to send events
/// (the app runs the effects).
pub trait EditorHost {
    fn editor(&self) -> &Editor;
    fn editor_mut(&mut self) -> &mut Editor;
    fn palette(&self) -> Palette;
    /// Whether the status line shows line:column and the word count.
    fn counts(&self) -> bool;
    /// The picture an image line's source (a path from the notes folder) shows, decoding or
    /// decoded: `None` when there is none to show (a URL, or not an image).
    fn picture(&self, src: &str) -> Option<rune::Image>;
    fn send_editor(&mut self, ev: Event, tx: &mut rune::Tx);
}
