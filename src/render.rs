use crate::config::Config;
use crate::theme::Theme;
use crossterm::terminal;
use std::io::{self, Write};
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::{as_24_bit_terminal_escaped, LinesWithEndings};
use termimad::MadSkin;

pub struct Renderer {
    skin: MadSkin,
    config: Config,
    syntax_set: SyntaxSet,
    theme_set: ThemeSet,
    width: usize,
}

impl Renderer {
    pub fn new(config: Config, theme: Theme) -> Self {
        let skin = theme.to_skin();
        let syntax_set = SyntaxSet::load_defaults_newlines();
        let theme_set = ThemeSet::load_defaults();

        let width = config.width.unwrap_or_else(|| {
            terminal::size().map(|(w, _)| w as usize).unwrap_or(80)
        });

        Self {
            skin,
            config,
            syntax_set,
            theme_set,
            width,
        }
    }

    pub fn render(&self, content: &str, writer: &mut dyn Write) -> io::Result<()> {
        if self.config.code.syntax_highlighting {
            self.render_with_syntax_highlighting(content, writer)
        } else {
            self.render_simple(content, writer)
        }
    }

    fn render_simple(&self, content: &str, writer: &mut dyn Write) -> io::Result<()> {
        let text = self.skin.term_text(content);
        write!(writer, "{}", text)
    }

    fn render_with_syntax_highlighting(&self, content: &str, writer: &mut dyn Write) -> io::Result<()> {
        let mut in_code_block = false;
        let mut code_lang = String::new();
        let mut code_buffer = String::new();
        let mut markdown_buffer = String::new();

        for line in content.lines() {
            if line.starts_with("```") {
                if in_code_block {
                    // End of code block - render it
                    self.render_code_block(&code_lang, &code_buffer, writer)?;
                    code_buffer.clear();
                    code_lang.clear();
                    in_code_block = false;
                } else {
                    // Start of code block - first flush markdown
                    if !markdown_buffer.is_empty() {
                        let text = self.skin.term_text(&markdown_buffer);
                        write!(writer, "{}", text)?;
                        markdown_buffer.clear();
                    }
                    code_lang = line.trim_start_matches('`').trim().to_string();
                    in_code_block = true;
                }
            } else if in_code_block {
                code_buffer.push_str(line);
                code_buffer.push('\n');
            } else {
                markdown_buffer.push_str(line);
                markdown_buffer.push('\n');
            }
        }

        // Flush remaining content
        if in_code_block {
            // Unclosed code block
            self.render_code_block(&code_lang, &code_buffer, writer)?;
        } else if !markdown_buffer.is_empty() {
            let text = self.skin.term_text(&markdown_buffer);
            write!(writer, "{}", text)?;
        }

        Ok(())
    }

    fn render_code_block(&self, lang: &str, code: &str, writer: &mut dyn Write) -> io::Result<()> {
        let syntax = self
            .syntax_set
            .find_syntax_by_token(lang)
            .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text());

        let theme_name = &self.config.code.theme;
        let theme = self.theme_set.themes.get(theme_name).unwrap_or_else(|| {
            self.theme_set
                .themes
                .get("base16-ocean.dark")
                .unwrap_or_else(|| self.theme_set.themes.values().next().unwrap())
        });

        let mut highlighter = HighlightLines::new(syntax, theme);

        // Print top border
        writeln!(writer, "\x1b[38;5;239m{}\x1b[0m", "─".repeat(self.width.min(80)))?;

        let show_line_numbers = self.config.code.line_numbers;
        let line_num_width = if show_line_numbers {
            code.lines().count().to_string().len()
        } else {
            0
        };

        for (i, line) in LinesWithEndings::from(code).enumerate() {
            let highlighted = highlighter
                .highlight_line(line, &self.syntax_set)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            let escaped = as_24_bit_terminal_escaped(&highlighted[..], false);

            if show_line_numbers {
                write!(
                    writer,
                    "\x1b[38;5;239m{:>width$} │\x1b[0m {}",
                    i + 1,
                    escaped,
                    width = line_num_width
                )?;
            } else {
                write!(writer, "  {}", escaped)?;
            }
        }

        // Reset and print bottom border
        write!(writer, "\x1b[0m")?;
        writeln!(writer, "\x1b[38;5;239m{}\x1b[0m", "─".repeat(self.width.min(80)))?;

        Ok(())
    }

    pub fn render_file_header(&self, filename: &str, writer: &mut dyn Write) -> io::Result<()> {
        let separator = "═".repeat(self.width.min(80));
        writeln!(writer, "\x1b[38;5;245m{}\x1b[0m", separator)?;
        writeln!(writer, "\x1b[1;38;5;81m  {}\x1b[0m", filename)?;
        writeln!(writer, "\x1b[38;5;245m{}\x1b[0m", separator)?;
        Ok(())
    }

    pub fn render_plain(content: &str, writer: &mut dyn Write) -> io::Result<()> {
        write!(writer, "{}", content)
    }

    pub fn render_with_line_numbers(content: &str, writer: &mut dyn Write) -> io::Result<()> {
        let line_count = content.lines().count();
        let width = line_count.to_string().len();

        for (i, line) in content.lines().enumerate() {
            writeln!(writer, "\x1b[38;5;239m{:>width$}\x1b[0m  {}", i + 1, line, width = width)?;
        }

        Ok(())
    }
}
