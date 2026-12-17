//! Every outside open goes through here (`clippy.toml` disallows `Tx::open_url` elsewhere): a
//! headless run (`--snap`, `--script`, `--video`) records the link to `RYMI_OPENS` instead of
//! opening a browser. After Rycast's `shell/opens.rs`.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use rune::Tx;

static HEADLESS: AtomicBool = AtomicBool::new(false);

/// Marks this run as one that only looks at the app.
pub fn set_headless(on: bool) {
    HEADLESS.store(on, Ordering::Relaxed);
}

/// Opens `url` in the browser (only http, https and mailto), or records it in a headless run.
pub fn url(tx: &mut Tx, url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")) {
        return;
    }
    if HEADLESS.load(Ordering::Relaxed) {
        if let Some(log) = rymi_platform::opens_log()
            && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log)
        {
            writeln!(f, "{url}").ok();
        }
        return;
    }
    #[allow(clippy::disallowed_methods)]
    if let Err(e) = tx.open_url(url) {
        eprintln!("rymi: can't open {url}: {e:?}");
    }
}
