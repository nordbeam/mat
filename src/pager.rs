use std::env;
use std::io::{self, Write};
use std::process::{Command, Stdio};

pub struct Pager {
    enabled: bool,
}

impl Pager {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub fn run<F>(self, f: F) -> io::Result<()>
    where
        F: FnOnce(&mut dyn Write) -> io::Result<()>,
    {
        if !self.enabled {
            let mut stdout = io::stdout();
            return f(&mut stdout);
        }

        let pager_cmd = env::var("PAGER").unwrap_or_else(|_| "less".to_string());
        let pager_args: Vec<&str> = if pager_cmd == "less" {
            vec!["-R", "-F", "-X"] // -R: raw control chars, -F: quit if one screen, -X: no init
        } else {
            vec![]
        };

        let child = Command::new(&pager_cmd)
            .args(&pager_args)
            .stdin(Stdio::piped())
            .spawn();

        match child {
            Ok(mut process) => {
                let result = if let Some(ref mut stdin) = process.stdin {
                    f(stdin)
                } else {
                    let mut stdout = io::stdout();
                    f(&mut stdout)
                };

                // Close stdin by dropping it
                drop(process.stdin.take());

                // Wait for pager to finish
                let _ = process.wait();

                result
            }
            Err(_) => {
                // Pager not available, fall back to stdout
                let mut stdout = io::stdout();
                f(&mut stdout)
            }
        }
    }
}
