//! The flash over text just yanked, as Neovim's highlight-on-yank: gold, so it reads apart from
//! the accent of the cursor and the Visual selection, a little too big at first, settling onto
//! the text and fading. Lines flash across the page; less than a line gets a pill round its text.
//!
//! An explicit state machine ([`Flash`], [`step`]) on the app's frame clock.

use rune::{El, LineFill, TextHighlight};
use rune_vim::Yank;
use rymi_ui::Palette;

/// Seconds the flash takes to settle to the text's size.
const SETTLE: f32 = 0.2;
/// Seconds before it starts to fade, and how long the fade takes.
const HOLD: f32 = 0.14;
const FADE: f32 = 0.36;
/// Points it starts out too big by.
const GROWN: f32 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Flash {
    /// Nothing to show. `seen` is the last yank flashed.
    Off { seen: u64 },
    /// Flashing `yank`, `age` seconds after the frame at `since`.
    Lit { yank: Yank, since: f64, age: f32 },
}

impl Default for Flash {
    fn default() -> Self {
        Flash::Off { seen: 0 }
    }
}

impl Flash {
    pub fn is_lit(&self) -> bool {
        matches!(self, Flash::Lit { .. })
    }

    fn seen(&self) -> u64 {
        match self {
            Flash::Off { seen } => *seen,
            Flash::Lit { yank, .. } => yank.id,
        }
    }
}

/// A frame at `now`, with the engine's last yank (gone once the text changes).
pub fn step(f: &mut Flash, yanked: Option<&Yank>, now: f64) {
    let seen = f.seen();
    let next = match (&*f, yanked) {
        (_, Some(y)) if y.id != seen => Flash::Lit { yank: y.clone(), since: now, age: 0.0 },
        (Flash::Lit { yank, since, .. }, Some(_)) if ((now - since) as f32) < HOLD + FADE => {
            Flash::Lit { yank: yank.clone(), since: *since, age: (now - since) as f32 }
        }
        _ => Flash::Off { seen },
    };
    *f = next;
}

/// The field with the flash behind its text.
pub fn paint(field: El, text: &str, f: &Flash, p: &Palette) -> El {
    let Flash::Lit { yank, age, .. } = f else { return field };
    let fade = ((age - HOLD) / FADE).clamp(0.0, 1.0);
    let light = 1.0 - fade * fade * (3.0 - 2.0 * fade);
    let grown = GROWN * (1.0 - (age / SETTLE).min(1.0)).powi(3);
    let fill = p.flash.alpha(0.36 * light);
    let range = yank.range.clone();
    if yank.linewise {
        // With its line break, so an empty line flashes too.
        let end = (range.end + 1).min(text.len());
        field.line_fill(LineFill::new(range.start, end).bg(fill).radius(6.0).outset(8.0 + grown, grown / 2.0))
    } else {
        let pill = TextHighlight::new(range, fill).pad(2.0 + grown).vpad(1.0 + grown / 2.0).radius(5.0);
        field.text_highlight(pill.ring(p.flash.alpha(0.7 * light), 1.0))
    }
}
