//! The `rymi` binary: `rymi <command>` drives the notes (`rymi_control`); with no command (or
//! Rune's own flags such as `--snap`), the app starts.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = rymi_control::main(&args, rymi_desktop::VERSION) {
        std::process::exit(code);
    }
    rymi_desktop::run();
}
