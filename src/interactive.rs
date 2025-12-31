use crate::markdown::{self, TocEntry};
use crate::render::Renderer;
use crate::search::SearchHighlighter;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{self, ClearType},
};
use std::io::{self, Write};

pub struct InteractiveViewer {
    content: String,
    rendered_lines: Vec<String>,
    scroll_offset: usize,
    search_pattern: Option<String>,
    search_matches: Vec<usize>,
    current_match: usize,
    toc: Vec<TocEntry>,
    show_help: bool,
    show_toc: bool,
    filename: String,
}

impl InteractiveViewer {
    pub fn new(content: String, rendered: String, filename: String) -> Self {
        let rendered_lines: Vec<String> = rendered.lines().map(|s| s.to_string()).collect();
        let toc = markdown::extract_toc(&content);

        Self {
            content,
            rendered_lines,
            scroll_offset: 0,
            search_pattern: None,
            search_matches: Vec::new(),
            current_match: 0,
            toc,
            show_help: false,
            show_toc: false,
            filename,
        }
    }

    pub fn run(&mut self) -> io::Result<()> {
        terminal::enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, terminal::EnterAlternateScreen, cursor::Hide)?;

        let result = self.event_loop(&mut stdout);

        execute!(stdout, cursor::Show, terminal::LeaveAlternateScreen)?;
        terminal::disable_raw_mode()?;

        result
    }

    fn event_loop(&mut self, stdout: &mut io::Stdout) -> io::Result<()> {
        loop {
            self.draw(stdout)?;

            if let Event::Key(key) = event::read()? {
                match self.handle_key(key) {
                    Action::Quit => break,
                    Action::Continue => {}
                    Action::Search => {
                        self.prompt_search(stdout)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) -> Action {
        let (_, height) = terminal::size().unwrap_or((80, 24));
        let page_size = (height as usize).saturating_sub(2);
        let max_scroll = self.rendered_lines.len().saturating_sub(page_size);

        match key.code {
            // Quit
            KeyCode::Char('q') | KeyCode::Esc => Action::Quit,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Action::Quit,

            // Navigation
            KeyCode::Char('j') | KeyCode::Down => {
                self.scroll_offset = (self.scroll_offset + 1).min(max_scroll);
                Action::Continue
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.scroll_offset = self.scroll_offset.saturating_sub(1);
                Action::Continue
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.scroll_offset = (self.scroll_offset + page_size / 2).min(max_scroll);
                Action::Continue
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.scroll_offset = self.scroll_offset.saturating_sub(page_size / 2);
                Action::Continue
            }
            KeyCode::Char(' ') | KeyCode::PageDown => {
                self.scroll_offset = (self.scroll_offset + page_size).min(max_scroll);
                Action::Continue
            }
            KeyCode::Char('b') | KeyCode::PageUp => {
                self.scroll_offset = self.scroll_offset.saturating_sub(page_size);
                Action::Continue
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.scroll_offset = 0;
                Action::Continue
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.scroll_offset = max_scroll;
                Action::Continue
            }

            // Search
            KeyCode::Char('/') => Action::Search,
            KeyCode::Char('n') => {
                self.next_match();
                Action::Continue
            }
            KeyCode::Char('N') => {
                self.prev_match();
                Action::Continue
            }

            // TOC
            KeyCode::Char('t') => {
                self.show_toc = !self.show_toc;
                self.show_help = false;
                Action::Continue
            }

            // Help
            KeyCode::Char('?') | KeyCode::Char('h') => {
                self.show_help = !self.show_help;
                self.show_toc = false;
                Action::Continue
            }

            // Jump to heading by number
            KeyCode::Char(c) if c.is_ascii_digit() => {
                let idx = c.to_digit(10).unwrap() as usize;
                if idx > 0 && idx <= self.toc.len() {
                    self.jump_to_heading(idx - 1);
                }
                Action::Continue
            }

            _ => Action::Continue,
        }
    }

    fn draw(&self, stdout: &mut io::Stdout) -> io::Result<()> {
        let (width, height) = terminal::size().unwrap_or((80, 24));
        let content_height = height as usize - 2; // Reserve 2 lines for status

        execute!(stdout, terminal::Clear(ClearType::All), cursor::MoveTo(0, 0))?;

        if self.show_help {
            self.draw_help(stdout, width as usize, content_height)?;
        } else if self.show_toc {
            self.draw_toc(stdout, width as usize, content_height)?;
        } else {
            self.draw_content(stdout, width as usize, content_height)?;
        }

        // Status bar
        self.draw_status_bar(stdout, width as usize, height)?;

        stdout.flush()
    }

    fn draw_content(&self, stdout: &mut io::Stdout, _width: usize, height: usize) -> io::Result<()> {
        let end = (self.scroll_offset + height).min(self.rendered_lines.len());

        for (i, line) in self.rendered_lines[self.scroll_offset..end].iter().enumerate() {
            execute!(stdout, cursor::MoveTo(0, i as u16))?;

            // Highlight search matches
            if let Some(ref pattern) = self.search_pattern {
                if let Ok(mut highlighter) = SearchHighlighter::new(pattern, true, true) {
                    let highlighted = highlighter.highlight(line);
                    write!(stdout, "{}", highlighted)?;
                } else {
                    write!(stdout, "{}", line)?;
                }
            } else {
                write!(stdout, "{}", line)?;
            }
        }

        Ok(())
    }

    fn draw_help(&self, stdout: &mut io::Stdout, _width: usize, _height: usize) -> io::Result<()> {
        let help = [
            ("Navigation", vec![
                ("j/↓", "Scroll down"),
                ("k/↑", "Scroll up"),
                ("Space/PgDn", "Page down"),
                ("b/PgUp", "Page up"),
                ("g/Home", "Go to top"),
                ("G/End", "Go to bottom"),
                ("Ctrl-d", "Half page down"),
                ("Ctrl-u", "Half page up"),
            ]),
            ("Search", vec![
                ("/", "Search"),
                ("n", "Next match"),
                ("N", "Previous match"),
            ]),
            ("Views", vec![
                ("t", "Toggle TOC"),
                ("1-9", "Jump to heading"),
                ("?/h", "Toggle help"),
            ]),
            ("Other", vec![
                ("q/Esc", "Quit"),
            ]),
        ];

        let mut y = 1;
        for (section, items) in &help {
            execute!(stdout, cursor::MoveTo(2, y))?;
            write!(stdout, "\x1b[1;38;5;81m{}\x1b[0m", section)?;
            y += 1;

            for (key, desc) in items {
                execute!(stdout, cursor::MoveTo(4, y))?;
                write!(stdout, "\x1b[33m{:12}\x1b[0m {}", key, desc)?;
                y += 1;
            }
            y += 1;
        }

        Ok(())
    }

    fn draw_toc(&self, stdout: &mut io::Stdout, _width: usize, _height: usize) -> io::Result<()> {
        execute!(stdout, cursor::MoveTo(2, 1))?;
        write!(stdout, "\x1b[1;38;5;81mTable of Contents\x1b[0m")?;

        for (i, entry) in self.toc.iter().enumerate().take(9) {
            let indent = "  ".repeat(entry.level as usize - 1);
            execute!(stdout, cursor::MoveTo(2, (i + 3) as u16))?;
            write!(
                stdout,
                "\x1b[33m{}\x1b[0m {}{}",
                i + 1,
                indent,
                entry.title
            )?;
        }

        execute!(stdout, cursor::MoveTo(2, (self.toc.len() + 5) as u16))?;
        write!(stdout, "\x1b[38;5;245mPress 1-9 to jump, t to close\x1b[0m")?;

        Ok(())
    }

    fn draw_status_bar(&self, stdout: &mut io::Stdout, width: usize, height: u16) -> io::Result<()> {
        let y = height - 1;
        execute!(stdout, cursor::MoveTo(0, y))?;

        // Background
        write!(stdout, "\x1b[48;5;236m")?;
        write!(stdout, "{:width$}", "", width = width)?;
        execute!(stdout, cursor::MoveTo(0, y))?;

        // Filename
        write!(stdout, "\x1b[1;38;5;81m {} \x1b[0;48;5;236m", self.filename)?;

        // Position
        let total = self.rendered_lines.len();
        let percent = if total == 0 {
            100
        } else {
            ((self.scroll_offset + 1) * 100) / total.max(1)
        };
        let pos = format!(" {}% ({}/{}) ", percent, self.scroll_offset + 1, total);

        // Search info
        let search_info = if let Some(ref pattern) = self.search_pattern {
            if self.search_matches.is_empty() {
                format!(" [no matches for '{}'] ", pattern)
            } else {
                format!(
                    " [{}/{}:'{}'] ",
                    self.current_match + 1,
                    self.search_matches.len(),
                    pattern
                )
            }
        } else {
            String::new()
        };

        // Help hint
        let hint = " ?:help t:toc q:quit ";

        // Right-align position
        let right_content = format!("{}{}{}", search_info, pos, hint);
        let right_start = width.saturating_sub(right_content.len());
        execute!(stdout, cursor::MoveTo(right_start as u16, y))?;
        write!(stdout, "{}", right_content)?;

        write!(stdout, "\x1b[0m")?;

        Ok(())
    }

    fn prompt_search(&mut self, stdout: &mut io::Stdout) -> io::Result<()> {
        let (_, height) = terminal::size().unwrap_or((80, 24));
        let y = height - 1;

        execute!(stdout, cursor::MoveTo(0, y))?;
        write!(stdout, "\x1b[48;5;236m{:80}\x1b[0m", "")?;
        execute!(stdout, cursor::MoveTo(0, y), cursor::Show)?;
        write!(stdout, "/")?;
        stdout.flush()?;

        let mut pattern = String::new();

        loop {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Enter => {
                        execute!(stdout, cursor::Hide)?;
                        if !pattern.is_empty() {
                            self.search(&pattern);
                        }
                        return Ok(());
                    }
                    KeyCode::Esc => {
                        execute!(stdout, cursor::Hide)?;
                        return Ok(());
                    }
                    KeyCode::Backspace => {
                        pattern.pop();
                    }
                    KeyCode::Char(c) => {
                        pattern.push(c);
                    }
                    _ => {}
                }

                // Update display
                execute!(stdout, cursor::MoveTo(0, y))?;
                write!(stdout, "\x1b[48;5;236m/{:79}\x1b[0m", pattern)?;
                execute!(stdout, cursor::MoveTo((pattern.len() + 1) as u16, y))?;
                stdout.flush()?;
            }
        }
    }

    fn search(&mut self, pattern: &str) {
        self.search_pattern = Some(pattern.to_string());
        self.search_matches.clear();
        self.current_match = 0;

        // Find all matching lines
        if let Ok(highlighter) = SearchHighlighter::new(pattern, true, false) {
            for (i, line) in self.rendered_lines.iter().enumerate() {
                // Strip ANSI codes for matching
                let plain = strip_ansi(line);
                if highlighter.has_matches(&plain) {
                    self.search_matches.push(i);
                }
            }
        }

        // Jump to first match
        if let Some(&first) = self.search_matches.first() {
            self.scroll_offset = first;
        }
    }

    fn next_match(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        self.current_match = (self.current_match + 1) % self.search_matches.len();
        self.scroll_offset = self.search_matches[self.current_match];
    }

    fn prev_match(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        self.current_match = if self.current_match == 0 {
            self.search_matches.len() - 1
        } else {
            self.current_match - 1
        };
        self.scroll_offset = self.search_matches[self.current_match];
    }

    fn jump_to_heading(&mut self, idx: usize) {
        if idx >= self.toc.len() {
            return;
        }

        let heading = &self.toc[idx].title;

        // Find the line with this heading
        for (i, line) in self.rendered_lines.iter().enumerate() {
            let plain = strip_ansi(line);
            if plain.contains(heading) {
                self.scroll_offset = i;
                self.show_toc = false;
                return;
            }
        }
    }
}

enum Action {
    Continue,
    Quit,
    Search,
}

fn strip_ansi(s: &str) -> String {
    let re = regex::Regex::new(r"\x1b\[[0-9;]*m").unwrap();
    re.replace_all(s, "").to_string()
}
