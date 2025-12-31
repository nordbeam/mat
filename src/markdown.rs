use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct TocEntry {
    pub level: u8,
    pub title: String,
    pub anchor: String,
}

#[derive(Debug, Clone)]
pub struct MarkdownStats {
    pub words: usize,
    pub characters: usize,
    pub lines: usize,
    pub paragraphs: usize,
    pub headings: usize,
    pub code_blocks: usize,
    pub links: usize,
    pub images: usize,
    pub lists: usize,
    pub tables: usize,
    pub reading_time_mins: usize,
}

#[derive(Debug, Clone)]
pub struct Frontmatter {
    pub raw: String,
    pub fields: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ParsedMarkdown {
    pub frontmatter: Option<Frontmatter>,
    pub content: String,
    pub toc: Vec<TocEntry>,
    pub links: Vec<String>,
    pub images: Vec<String>,
}

pub fn parse_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
}

pub fn parse(content: &str) -> ParsedMarkdown {
    let (frontmatter, body) = extract_frontmatter(content);
    let toc = extract_toc(&body);
    let (links, images) = extract_links(&body);

    ParsedMarkdown {
        frontmatter,
        content: body,
        toc,
        links,
        images,
    }
}

pub fn extract_frontmatter(content: &str) -> (Option<Frontmatter>, String) {
    let trimmed = content.trim_start();

    if !trimmed.starts_with("---") {
        return (None, content.to_string());
    }

    let after_start = &trimmed[3..];
    if let Some(end_pos) = after_start.find("\n---") {
        let yaml_content = &after_start[..end_pos].trim();
        let remaining = &after_start[end_pos + 4..].trim_start();

        let mut fields = HashMap::new();
        for line in yaml_content.lines() {
            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim().to_string();
                let value = value.trim().trim_matches('"').trim_matches('\'').to_string();
                fields.insert(key, value);
            }
        }

        let fm = Frontmatter {
            raw: yaml_content.to_string(),
            fields,
        };

        return (Some(fm), remaining.to_string());
    }

    (None, content.to_string())
}

pub fn extract_toc(content: &str) -> Vec<TocEntry> {
    let parser = Parser::new_ext(content, parse_options());
    let mut toc = Vec::new();
    let mut in_heading = false;
    let mut current_level = 0u8;
    let mut current_title = String::new();

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                in_heading = true;
                current_level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                current_title.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                if in_heading && !current_title.is_empty() {
                    let anchor = slugify(&current_title);
                    toc.push(TocEntry {
                        level: current_level,
                        title: current_title.clone(),
                        anchor,
                    });
                }
                in_heading = false;
            }
            Event::Text(text) | Event::Code(text) if in_heading => {
                current_title.push_str(&text);
            }
            _ => {}
        }
    }

    toc
}

pub fn extract_links(content: &str) -> (Vec<String>, Vec<String>) {
    let parser = Parser::new_ext(content, parse_options());
    let mut links = Vec::new();
    let mut images = Vec::new();

    for event in parser {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                links.push(dest_url.to_string());
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                images.push(dest_url.to_string());
            }
            _ => {}
        }
    }

    (links, images)
}

pub fn extract_section(content: &str, section_name: &str) -> Option<String> {
    let toc = extract_toc(content);
    let section_name_lower = section_name.to_lowercase();

    // Find the target section
    let target_idx = toc.iter().position(|e| {
        e.title.to_lowercase() == section_name_lower
            || e.title.to_lowercase().contains(&section_name_lower)
    })?;

    let target = &toc[target_idx];
    let target_level = target.level;

    // Find where section ends (next heading of same or higher level)
    let end_idx = toc[target_idx + 1..]
        .iter()
        .position(|e| e.level <= target_level)
        .map(|i| target_idx + 1 + i);

    // Now extract the text from content
    let lines: Vec<&str> = content.lines().collect();
    let mut in_section = false;
    let mut section_lines = Vec::new();
    let mut current_heading_count = 0;

    for line in &lines {
        let trimmed = line.trim_start();

        // Check if this is a heading
        if trimmed.starts_with('#') {
            current_heading_count += 1;

            // Check if we've reached our target
            if !in_section && current_heading_count == target_idx + 1 {
                in_section = true;
                section_lines.push(*line);
                continue;
            }

            // Check if we've passed our section
            if in_section {
                if let Some(end) = end_idx {
                    if current_heading_count == end + 1 {
                        break;
                    }
                }
            }
        }

        if in_section {
            section_lines.push(*line);
        }
    }

    if section_lines.is_empty() {
        None
    } else {
        Some(section_lines.join("\n"))
    }
}

pub fn compute_stats(content: &str) -> MarkdownStats {
    let parser = Parser::new_ext(content, parse_options());

    let mut words = 0;
    let mut characters = 0;
    let mut paragraphs = 0;
    let mut headings = 0;
    let mut code_blocks = 0;
    let mut links = 0;
    let mut images = 0;
    let mut lists = 0;
    let mut tables = 0;

    for event in parser {
        match event {
            Event::Start(Tag::Paragraph) => {
                paragraphs += 1;
            }
            Event::Start(Tag::Heading { .. }) => headings += 1,
            Event::Start(Tag::CodeBlock(_)) => code_blocks += 1,
            Event::Start(Tag::Link { .. }) => links += 1,
            Event::Start(Tag::Image { .. }) => images += 1,
            Event::Start(Tag::List(_)) => lists += 1,
            Event::Start(Tag::Table(_)) => tables += 1,
            Event::Text(text) | Event::Code(text) => {
                let text_str = text.as_ref();
                characters += text_str.chars().count();
                words += text_str.split_whitespace().count();
            }
            _ => {}
        }
    }

    let lines = content.lines().count();
    // Average reading speed: ~200-250 wpm
    let reading_time_mins = (words as f64 / 200.0).ceil() as usize;

    MarkdownStats {
        words,
        characters,
        lines,
        paragraphs,
        headings,
        code_blocks,
        links,
        images,
        lists,
        tables,
        reading_time_mins: reading_time_mins.max(1),
    }
}

fn slugify(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c
            } else if c.is_whitespace() || c == '-' || c == '_' {
                '-'
            } else {
                '\0'
            }
        })
        .filter(|&c| c != '\0')
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

pub fn format_toc(toc: &[TocEntry], use_color: bool) -> String {
    let mut output = String::new();

    for entry in toc {
        let indent = "  ".repeat((entry.level - 1) as usize);
        let bullet = match entry.level {
            1 => "●",
            2 => "○",
            3 => "◆",
            _ => "◇",
        };

        if use_color {
            let color = match entry.level {
                1 => "\x1b[1;38;5;81m",  // Bold cyan
                2 => "\x1b[38;5;117m",   // Light blue
                3 => "\x1b[38;5;151m",   // Light green
                _ => "\x1b[38;5;250m",   // Gray
            };
            output.push_str(&format!(
                "{}{}{} {}\x1b[0m\n",
                indent, color, bullet, entry.title
            ));
        } else {
            output.push_str(&format!("{}{} {}\n", indent, bullet, entry.title));
        }
    }

    output
}

pub fn format_stats(stats: &MarkdownStats, use_color: bool) -> String {
    let mut output = String::new();

    let label_color = if use_color { "\x1b[38;5;245m" } else { "" };
    let value_color = if use_color { "\x1b[1;38;5;81m" } else { "" };
    let reset = if use_color { "\x1b[0m" } else { "" };

    output.push_str(&format!(
        "{}Words:{}        {}{}{}\n",
        label_color, reset, value_color, stats.words, reset
    ));
    output.push_str(&format!(
        "{}Characters:{}   {}{}{}\n",
        label_color, reset, value_color, stats.characters, reset
    ));
    output.push_str(&format!(
        "{}Lines:{}        {}{}{}\n",
        label_color, reset, value_color, stats.lines, reset
    ));
    output.push_str(&format!(
        "{}Paragraphs:{}   {}{}{}\n",
        label_color, reset, value_color, stats.paragraphs, reset
    ));
    output.push_str(&format!(
        "{}Headings:{}     {}{}{}\n",
        label_color, reset, value_color, stats.headings, reset
    ));
    output.push_str(&format!(
        "{}Code blocks:{}  {}{}{}\n",
        label_color, reset, value_color, stats.code_blocks, reset
    ));
    output.push_str(&format!(
        "{}Links:{}        {}{}{}\n",
        label_color, reset, value_color, stats.links, reset
    ));
    output.push_str(&format!(
        "{}Images:{}       {}{}{}\n",
        label_color, reset, value_color, stats.images, reset
    ));
    output.push_str(&format!(
        "{}Lists:{}        {}{}{}\n",
        label_color, reset, value_color, stats.lists, reset
    ));
    output.push_str(&format!(
        "{}Tables:{}       {}{}{}\n",
        label_color, reset, value_color, stats.tables, reset
    ));
    output.push_str(&format!(
        "{}Read time:{}    {}{} min{}{}\n",
        label_color,
        reset,
        value_color,
        stats.reading_time_mins,
        if stats.reading_time_mins == 1 { "" } else { "s" },
        reset
    ));

    output
}
