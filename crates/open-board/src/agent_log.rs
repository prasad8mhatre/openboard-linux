use std::fs::OpenOptions;
use std::io::Write;

/// Writes deterministic UTF-8 lines to `APP_LOG` (when set) as well as stdout,
/// so agent harnesses always capture output cleanly even under display servers.
pub fn line(msg: impl AsRef<str>) {
    let text = msg.as_ref();
    println!("{text}");
    if let Ok(path) = std::env::var("APP_LOG")
        && !path.is_empty()
        && let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path)
    {
        let _ = writeln!(f, "{text}");
    }
}

pub fn exit(code: i32) -> ! {
    std::process::exit(code);
}
