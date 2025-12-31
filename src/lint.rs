use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct LintWarning {
    pub line: usize,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

pub struct LintResult {
    pub warnings: Vec<LintWarning>,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
}

pub fn lint(content: &str) -> LintResult {
    let mut warnings = Vec::new();

    // Run all lint checks
    warnings.extend(check_heading_structure(content));
    warnings.extend(check_line_length(content));
    warnings.extend(check_trailing_whitespace(content));
    warnings.extend(check_multiple_blank_lines(content));
    warnings.extend(check_missing_alt_text(content));
    warnings.extend(check_broken_links_syntax(content));
    warnings.extend(check_inconsistent_list_markers(content));
    warnings.extend(check_heading_punctuation(content));
    warnings.extend(check_code_fence_language(content));
    warnings.extend(check_duplicate_headings(content));

    // Sort by line number
    warnings.sort_by_key(|w| w.line);

    let error_count = warnings.iter().filter(|w| w.severity == Severity::Error).count();
    let warning_count = warnings.iter().filter(|w| w.severity == Severity::Warning).count();
    let info_count = warnings.iter().filter(|w| w.severity == Severity::Info).count();

    LintResult {
        warnings,
        error_count,
        warning_count,
        info_count,
    }
}

fn check_heading_structure(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();
    let options = Options::empty();
    let parser = Parser::new_ext(content, options);

    let mut last_level = 0u8;
    let mut line_map = build_line_map(content);
    let mut offset = 0;
    let mut has_h1 = false;
    let mut h1_count = 0;

    for (event, range) in parser.into_offset_iter() {
        if let Event::Start(Tag::Heading { level, .. }) = event {
            let current_level = match level {
                HeadingLevel::H1 => 1,
                HeadingLevel::H2 => 2,
                HeadingLevel::H3 => 3,
                HeadingLevel::H4 => 4,
                HeadingLevel::H5 => 5,
                HeadingLevel::H6 => 6,
            };

            let line = offset_to_line(&line_map, range.start);

            if current_level == 1 {
                h1_count += 1;
                has_h1 = true;
            }

            // Check for skipped levels
            if last_level > 0 && current_level > last_level + 1 {
                warnings.push(LintWarning {
                    line,
                    severity: Severity::Warning,
                    code: "MD001",
                    message: format!(
                        "Heading levels should increment by one (H{} to H{})",
                        last_level, current_level
                    ),
                });
            }

            last_level = current_level;
        }
    }

    // Check for missing H1
    if !has_h1 {
        warnings.push(LintWarning {
            line: 1,
            severity: Severity::Info,
            code: "MD002",
            message: "Document should have a top-level heading (H1)".to_string(),
        });
    }

    // Check for multiple H1s
    if h1_count > 1 {
        warnings.push(LintWarning {
            line: 1,
            severity: Severity::Warning,
            code: "MD003",
            message: format!("Multiple H1 headings found ({})", h1_count),
        });
    }

    warnings
}

fn check_line_length(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();
    let max_length = 120;

    for (i, line) in content.lines().enumerate() {
        // Skip code blocks and links
        if line.trim().starts_with("```") || line.contains("](http") {
            continue;
        }

        if line.len() > max_length {
            warnings.push(LintWarning {
                line: i + 1,
                severity: Severity::Info,
                code: "MD013",
                message: format!("Line exceeds {} characters ({})", max_length, line.len()),
            });
        }
    }

    warnings
}

fn check_trailing_whitespace(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();

    for (i, line) in content.lines().enumerate() {
        if line.ends_with(' ') || line.ends_with('\t') {
            // Allow two trailing spaces (markdown line break)
            if !line.ends_with("  ") {
                warnings.push(LintWarning {
                    line: i + 1,
                    severity: Severity::Info,
                    code: "MD009",
                    message: "Trailing whitespace".to_string(),
                });
            }
        }
    }

    warnings
}

fn check_multiple_blank_lines(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();
    let mut blank_count = 0;

    for (i, line) in content.lines().enumerate() {
        if line.trim().is_empty() {
            blank_count += 1;
            if blank_count > 1 {
                warnings.push(LintWarning {
                    line: i + 1,
                    severity: Severity::Info,
                    code: "MD012",
                    message: "Multiple consecutive blank lines".to_string(),
                });
            }
        } else {
            blank_count = 0;
        }
    }

    warnings
}

fn check_missing_alt_text(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();
    let options = Options::empty();
    let parser = Parser::new_ext(content, options);
    let line_map = build_line_map(content);

    for (event, range) in parser.into_offset_iter() {
        if let Event::Start(Tag::Image { title, .. }) = event {
            let line = offset_to_line(&line_map, range.start);
            if title.is_empty() {
                warnings.push(LintWarning {
                    line,
                    severity: Severity::Warning,
                    code: "MD045",
                    message: "Images should have alt text".to_string(),
                });
            }
        }
    }

    warnings
}

fn check_broken_links_syntax(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();

    for (i, line) in content.lines().enumerate() {
        // Check for malformed links: [text]( url) or [text](url )
        if line.contains("](") && (line.contains("( ") || line.contains(" )")) {
            warnings.push(LintWarning {
                line: i + 1,
                severity: Severity::Warning,
                code: "MD039",
                message: "Link URL contains leading/trailing spaces".to_string(),
            });
        }

        // Check for empty links
        if line.contains("[]()") || line.contains("[](") && line.contains("()") {
            warnings.push(LintWarning {
                line: i + 1,
                severity: Severity::Error,
                code: "MD042",
                message: "Empty link".to_string(),
            });
        }
    }

    warnings
}

fn check_inconsistent_list_markers(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();
    let mut first_marker: Option<char> = None;

    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();

        if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
            let marker = trimmed.chars().next().unwrap();

            match first_marker {
                None => first_marker = Some(marker),
                Some(m) if m != marker => {
                    warnings.push(LintWarning {
                        line: i + 1,
                        severity: Severity::Info,
                        code: "MD004",
                        message: format!(
                            "Inconsistent list marker '{}' (document uses '{}')",
                            marker, m
                        ),
                    });
                }
                _ => {}
            }
        }
    }

    warnings
}

fn check_heading_punctuation(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();

    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            let heading_text = trimmed.trim_start_matches('#').trim();
            if heading_text.ends_with('.') || heading_text.ends_with(':') {
                warnings.push(LintWarning {
                    line: i + 1,
                    severity: Severity::Info,
                    code: "MD026",
                    message: "Trailing punctuation in heading".to_string(),
                });
            }
        }
    }

    warnings
}

fn check_code_fence_language(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();
    let mut in_code_block = false;

    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim();

        if trimmed.starts_with("```") {
            if !in_code_block {
                in_code_block = true;
                let lang = trimmed.trim_start_matches('`').trim();
                if lang.is_empty() {
                    warnings.push(LintWarning {
                        line: i + 1,
                        severity: Severity::Info,
                        code: "MD040",
                        message: "Code fence should specify a language".to_string(),
                    });
                }
            } else {
                in_code_block = false;
            }
        }
    }

    warnings
}

fn check_duplicate_headings(content: &str) -> Vec<LintWarning> {
    let mut warnings = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            let heading = trimmed.trim_start_matches('#').trim().to_lowercase();
            if seen.contains(&heading) {
                warnings.push(LintWarning {
                    line: i + 1,
                    severity: Severity::Warning,
                    code: "MD024",
                    message: format!("Duplicate heading: '{}'", heading),
                });
            }
            seen.insert(heading);
        }
    }

    warnings
}

fn build_line_map(content: &str) -> Vec<usize> {
    let mut map = vec![0];
    for (i, c) in content.char_indices() {
        if c == '\n' {
            map.push(i + 1);
        }
    }
    map
}

fn offset_to_line(line_map: &[usize], offset: usize) -> usize {
    match line_map.binary_search(&offset) {
        Ok(i) => i + 1,
        Err(i) => i,
    }
}

pub fn format_lint_results(result: &LintResult, use_color: bool) -> String {
    let mut output = String::new();

    for warning in &result.warnings {
        let (severity_str, color) = match warning.severity {
            Severity::Error => ("error", "\x1b[31m"),
            Severity::Warning => ("warning", "\x1b[33m"),
            Severity::Info => ("info", "\x1b[38;5;245m"),
        };

        if use_color {
            output.push_str(&format!(
                "{}:{}: {}{}\x1b[0m [{}] {}\n",
                warning.line,
                1,
                color,
                severity_str,
                warning.code,
                warning.message
            ));
        } else {
            output.push_str(&format!(
                "{}:{}: {} [{}] {}\n",
                warning.line, 1, severity_str, warning.code, warning.message
            ));
        }
    }

    // Summary
    if use_color {
        output.push_str(&format!(
            "\n\x1b[31m{} error(s)\x1b[0m, \x1b[33m{} warning(s)\x1b[0m, \x1b[38;5;245m{} info\x1b[0m\n",
            result.error_count, result.warning_count, result.info_count
        ));
    } else {
        output.push_str(&format!(
            "\n{} error(s), {} warning(s), {} info\n",
            result.error_count, result.warning_count, result.info_count
        ));
    }

    output
}
