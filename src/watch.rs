use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

pub fn watch_file<F>(path: &Path, mut callback: F) -> notify::Result<()>
where
    F: FnMut() -> bool,
{
    let (tx, rx) = channel();

    let mut watcher = RecommendedWatcher::new(
        move |res: Result<Event, _>| {
            if let Ok(event) = res {
                if event.kind.is_modify() || event.kind.is_create() {
                    let _ = tx.send(());
                }
            }
        },
        Config::default().with_poll_interval(Duration::from_millis(500)),
    )?;

    watcher.watch(path, RecursiveMode::NonRecursive)?;

    println!("\x1b[38;5;245mWatching for changes... (Ctrl+C to exit)\x1b[0m\n");

    // Initial render
    if !callback() {
        return Ok(());
    }

    // Watch for changes
    loop {
        match rx.recv() {
            Ok(_) => {
                // Clear screen
                print!("\x1b[2J\x1b[H");

                // Small delay to let file finish writing
                std::thread::sleep(Duration::from_millis(100));

                if !callback() {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    Ok(())
}
