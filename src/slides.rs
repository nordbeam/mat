use crate::markdown;
use crate::render::Renderer;
use crate::config::Config;
use crate::theme::Theme;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{self, ClearType},
};
use std::io::{self, Write};

pub struct SlideShow {
    slides: Vec<Slide>,
    current: usize,
    renderer: Renderer,
}

struct Slide {
    title: String,
    content: String,
    rendered: String,
}

impl SlideShow {
    pub fn new(content: &str, config: Config, theme: Theme) -> Self {
        let renderer = Renderer::new(config, theme);
        let slides = parse_slides(content, &renderer);

        Self {
            slides,
            current: 0,
            renderer,
        }
    }

    pub fn run(&mut self) -> io::Result<()> {
        if self.slides.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "No slides found (use --- or ## to separate slides)",
            ));
        }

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
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,

                    // Navigation
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') | KeyCode::Enter => {
                        if self.current < self.slides.len() - 1 {
                            self.current += 1;
                        }
                    }
                    KeyCode::Left | KeyCode::Char('h') | KeyCode::Backspace => {
                        if self.current > 0 {
                            self.current -= 1;
                        }
                    }
                    KeyCode::Home | KeyCode::Char('g') => {
                        self.current = 0;
                    }
                    KeyCode::End | KeyCode::Char('G') => {
                        self.current = self.slides.len() - 1;
                    }

                    // Jump to slide by number
                    KeyCode::Char(c) if c.is_ascii_digit() => {
                        let num = c.to_digit(10).unwrap() as usize;
                        if num > 0 && num <= self.slides.len() {
                            self.current = num - 1;
                        }
                    }

                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn draw(&self, stdout: &mut io::Stdout) -> io::Result<()> {
        let (width, height) = terminal::size().unwrap_or((80, 24));
        let slide = &self.slides[self.current];

        execute!(stdout, terminal::Clear(ClearType::All))?;

        // Draw top border
        execute!(stdout, cursor::MoveTo(0, 0))?;
        write!(
            stdout,
            "\x1b[38;5;240m{}\x1b[0m",
            "─".repeat(width as usize)
        )?;

        // Draw title
        let title_y = 2;
        execute!(stdout, cursor::MoveTo(4, title_y))?;
        write!(stdout, "\x1b[1;38;5;81m{}\x1b[0m", slide.title)?;

        // Draw content
        let content_start = 4;
        for (i, line) in slide.rendered.lines().enumerate() {
            let y = content_start + i as u16;
            if y >= height - 3 {
                break;
            }
            execute!(stdout, cursor::MoveTo(4, y))?;
            write!(stdout, "{}", line)?;
        }

        // Draw bottom bar
        let bar_y = height - 2;
        execute!(stdout, cursor::MoveTo(0, bar_y))?;
        write!(
            stdout,
            "\x1b[38;5;240m{}\x1b[0m",
            "─".repeat(width as usize)
        )?;

        // Draw status
        execute!(stdout, cursor::MoveTo(0, height - 1))?;
        write!(stdout, "\x1b[48;5;236m{:width$}\x1b[0m", "", width = width as usize)?;
        execute!(stdout, cursor::MoveTo(2, height - 1))?;
        write!(
            stdout,
            "\x1b[48;5;236m\x1b[38;5;245m Slide {}/{} \x1b[0m",
            self.current + 1,
            self.slides.len()
        )?;

        // Progress bar
        let progress_width = (width as usize).saturating_sub(30);
        let filled = (self.current + 1) * progress_width / self.slides.len();
        let progress_x = width - progress_width as u16 - 2;
        execute!(stdout, cursor::MoveTo(progress_x, height - 1))?;
        write!(
            stdout,
            "\x1b[48;5;236m\x1b[38;5;81m{}\x1b[38;5;240m{}\x1b[0m",
            "█".repeat(filled),
            "░".repeat(progress_width - filled)
        )?;

        // Controls hint
        let hint = " ←/→:nav  q:quit ";
        execute!(stdout, cursor::MoveTo((width as usize - hint.len() - 2) as u16, height - 1))?;
        write!(stdout, "\x1b[48;5;236m\x1b[38;5;245m{}\x1b[0m", hint)?;

        stdout.flush()
    }
}

fn parse_slides(content: &str, renderer: &Renderer) -> Vec<Slide> {
    let mut slides = Vec::new();

    // Split by horizontal rules or H2 headings
    let sections = split_into_sections(content);

    for section in sections {
        let section = section.trim();
        if section.is_empty() {
            continue;
        }

        // Extract title (first heading or first line)
        let title = extract_title(section);

        // Render the content
        let mut rendered = Vec::new();
        if let Ok(()) = renderer.render(section, &mut rendered) {
            let rendered_str = String::from_utf8_lossy(&rendered).to_string();
            slides.push(Slide {
                title,
                content: section.to_string(),
                rendered: rendered_str,
            });
        }
    }

    // If no slides were created, treat whole document as one slide
    if slides.is_empty() {
        let title = extract_title(content);
        let mut rendered = Vec::new();
        if let Ok(()) = renderer.render(content, &mut rendered) {
            let rendered_str = String::from_utf8_lossy(&rendered).to_string();
            slides.push(Slide {
                title,
                content: content.to_string(),
                rendered: rendered_str,
            });
        }
    }

    slides
}

fn split_into_sections(content: &str) -> Vec<String> {
    let mut sections = Vec::new();
    let mut current = String::new();
    let mut prev_was_blank = false;

    for line in content.lines() {
        let trimmed = line.trim();

        // Check for horizontal rule (slide separator)
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            if !current.trim().is_empty() {
                sections.push(current.clone());
                current.clear();
            }
            prev_was_blank = false;
            continue;
        }

        // Check for H1/H2 (new slide)
        if (trimmed.starts_with("# ") || trimmed.starts_with("## ")) && prev_was_blank {
            if !current.trim().is_empty() {
                sections.push(current.clone());
                current.clear();
            }
        }

        current.push_str(line);
        current.push('\n');
        prev_was_blank = trimmed.is_empty();
    }

    if !current.trim().is_empty() {
        sections.push(current);
    }

    sections
}

fn extract_title(content: &str) -> String {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            return trimmed.trim_start_matches('#').trim().to_string();
        }
    }

    // Use first non-empty line
    for line in content.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            return trimmed.chars().take(50).collect();
        }
    }

    "Untitled".to_string()
}
