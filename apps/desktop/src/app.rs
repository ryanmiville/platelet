//! [`App`]: the window's state. Kept small: each feature's state is its own value, and what the
//! surfaces share is [`Core`](crate::shell::Core).

use rune::AppHandle;
use rymi_feature_confirm::Phase as Confirm;
use rymi_feature_editor::Editor;
use rymi_feature_palette::CommandPalette;
use rymi_feature_settings::Phase as Settings;
use rymi_feature_switcher::Switcher;

use crate::shell::{Core, Shell};

pub struct App {
    /// The notes, the shared prefs, and the inbox background threads report through.
    pub core: Core,
    pub editor: Editor,
    pub switcher: Switcher,
    /// The command palette (⌘K).
    pub palette: CommandPalette,
    /// The question before a note is deleted.
    pub confirm: Confirm,
    /// The Settings window (⌘,): closed or open on a page.
    pub settings: Settings,
    /// The window's own state: shown or hidden, the appearance drawing.
    pub shell: Shell,
    /// This window, to show and hide it (none in headless runs).
    pub me: Option<AppHandle<App>>,
}

impl App {
    /// Loads the prefs and the note last shown (seeding a welcome note on the very first run).
    pub fn new(me: Option<AppHandle<App>>) -> Self {
        let mut app = App { core: Core::load(), editor: Editor::default(), switcher: Switcher::default(), palette: CommandPalette::default(), confirm: Confirm::default(), settings: Settings::default(), shell: Shell::default(), me };
        crate::shell::notes::start(&mut app);
        app
    }
}
