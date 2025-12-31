use regex::{Regex, RegexBuilder};
use std::io::{self, Write};

pub struct SearchHighlighter {
    pattern: Regex,
    highlight_start: String,
    highlight_end: String,
    match_count: usize,
}

impl SearchHighlighter {
    pub fn new(pattern: &str, case_insensitive: bool, use_color: bool) -> io::Result<Self> {
        let regex = RegexBuilder::new(pattern)
            .case_insensitive(case_insensitive)
            .build()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;

        let (highlight_start, highlight_end) = if use_color {
            // Bright yellow background, black text
            ("\x1b[43;30m".to_string(), "\x1b[0m".to_string())
        } else {
            (">>".to_string(), "<<".to_string())
        };

        Ok(Self {
            pattern: regex,
            highlight_start,
            highlight_end,
            match_count: 0,
        })
    }

    pub fn highlight(&mut self, text: &str) -> String {
        let mut result = String::new();
        let mut last_end = 0;

        for mat in self.pattern.find_iter(text) {
            self.match_count += 1;
            result.push_str(&text[last_end..mat.start()]);
            result.push_str(&self.highlight_start);
            result.push_str(mat.as_str());
            result.push_str(&self.highlight_end);
            last_end = mat.end();
        }

        result.push_str(&text[last_end..]);
        result
    }

    pub fn highlight_lines(&mut self, content: &str) -> String {
        content
            .lines()
            .map(|line| self.highlight(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn match_count(&self) -> usize {
        self.match_count
    }

    pub fn has_matches(&self, text: &str) -> bool {
        self.pattern.is_match(text)
    }

    /// Get line numbers containing matches
    pub fn matching_lines(&self, content: &str) -> Vec<usize> {
        content
            .lines()
            .enumerate()
            .filter(|(_, line)| self.pattern.is_match(line))
            .map(|(i, _)| i + 1)
            .collect()
    }
}

/// Search and display with context
pub fn search_with_context(
    content: &str,
    pattern: &str,
    context_lines: usize,
    case_insensitive: bool,
    use_color: bool,
    writer: &mut dyn Write,
) -> io::Result<usize> {
    let mut highlighter = SearchHighlighter::new(pattern, case_insensitive, use_color)?;
    let lines: Vec<&str> = content.lines().collect();
    let matching = highlighter.matching_lines(content);

    if matching.is_empty() {
        return Ok(0);
    }

    let mut printed_lines = std::collections::HashSet::new();
    let mut last_printed = 0;

    for &line_num in &matching {
        let start = line_num.saturating_sub(context_lines + 1);
        let end = (line_num + context_lines).min(lines.len());

        // Print separator if there's a gap
        if last_printed > 0 && start > last_printed + 1 {
            if use_color {
                writeln!(writer, "\x1b[38;5;245m...\x1b[0m")?;
            } else {
                writeln!(writer, "...")?;
            }
        }

        for i in start..end {
            if printed_lines.contains(&i) {
                continue;
            }
            printed_lines.insert(i);

            let line = lines[i];
            let line_num_display = i + 1;
            let is_match_line = matching.contains(&line_num_display);

            if use_color {
                let prefix = if is_match_line {
                    "\x1b[32m"
                } else {
                    "\x1b[38;5;245m"
                };
                write!(writer, "{}{:>4}\x1b[0m ", prefix, line_num_display)?;

                if is_match_line {
                    let highlighted = highlighter.highlight(line);
                    writeln!(writer, "{}", highlighted)?;
                } else {
                    writeln!(writer, "\x1b[38;5;245m{}\x1b[0m", line)?;
                }
            } else {
                let marker = if is_match_line { ">" } else { " " };
                writeln!(writer, "{}{:>4} {}", marker, line_num_display, line)?;
            }

            last_printed = i;
        }
    }

    Ok(matching.len())
}

/// Summary of search results
pub fn format_search_summary(pattern: &str, match_count: usize, line_count: usize, use_color: bool) -> String {
    if use_color {
        if match_count == 0 {
            format!("\x1b[33mNo matches for '{}'\x1b[0m", pattern)
        } else {
            format!(
                "\x1b[32m{} match{} on {} line{} for '{}'\x1b[0m",
                match_count,
                if match_count == 1 { "" } else { "es" },
                line_count,
                if line_count == 1 { "" } else { "s" },
                pattern
            )
        }
    } else {
        if match_count == 0 {
            format!("No matches for '{}'", pattern)
        } else {
            format!(
                "{} match{} on {} line{} for '{}'",
                match_count,
                if match_count == 1 { "" } else { "es" },
                line_count,
                if line_count == 1 { "" } else { "s" },
                pattern
            )
        }
    }
}
