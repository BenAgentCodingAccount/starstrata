//! Thin binary entry point: parse CLI and hand off to the launcher.

fn main() {
    if let Err(err) = starstrata::launcher::run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
