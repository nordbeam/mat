
#[derive(Debug, Clone, PartialEq)]
pub enum DiffType {
    Same,
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub diff_type: DiffType,
    pub line_a: Option<String>,
    pub line_b: Option<String>,
    pub line_num_a: Option<usize>,
    pub line_num_b: Option<usize>,
}

pub fn diff_lines(content_a: &str, content_b: &str) -> Vec<DiffLine> {
    let lines_a: Vec<&str> = content_a.lines().collect();
    let lines_b: Vec<&str> = content_b.lines().collect();

    // Simple LCS-based diff
    let lcs = compute_lcs(&lines_a, &lines_b);
    let mut result = Vec::new();

    let mut i = 0;
    let mut j = 0;
    let mut lcs_idx = 0;

    while i < lines_a.len() || j < lines_b.len() {
        if lcs_idx < lcs.len() {
            let (lcs_i, lcs_j) = lcs[lcs_idx];

            // Output removed lines from A
            while i < lcs_i {
                result.push(DiffLine {
                    diff_type: DiffType::Removed,
                    line_a: Some(lines_a[i].to_string()),
                    line_b: None,
                    line_num_a: Some(i + 1),
                    line_num_b: None,
                });
                i += 1;
            }

            // Output added lines from B
            while j < lcs_j {
                result.push(DiffLine {
                    diff_type: DiffType::Added,
                    line_a: None,
                    line_b: Some(lines_b[j].to_string()),
                    line_num_a: None,
                    line_num_b: Some(j + 1),
                });
                j += 1;
            }

            // Output common line
            result.push(DiffLine {
                diff_type: DiffType::Same,
                line_a: Some(lines_a[i].to_string()),
                line_b: Some(lines_b[j].to_string()),
                line_num_a: Some(i + 1),
                line_num_b: Some(j + 1),
            });
            i += 1;
            j += 1;
            lcs_idx += 1;
        } else {
            // Output remaining lines
            while i < lines_a.len() {
                result.push(DiffLine {
                    diff_type: DiffType::Removed,
                    line_a: Some(lines_a[i].to_string()),
                    line_b: None,
                    line_num_a: Some(i + 1),
                    line_num_b: None,
                });
                i += 1;
            }

            while j < lines_b.len() {
                result.push(DiffLine {
                    diff_type: DiffType::Added,
                    line_a: None,
                    line_b: Some(lines_b[j].to_string()),
                    line_num_a: None,
                    line_num_b: Some(j + 1),
                });
                j += 1;
            }
        }
    }

    result
}

fn compute_lcs<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<(usize, usize)> {
    let m = a.len();
    let n = b.len();

    // Build LCS table
    let mut dp = vec![vec![0usize; n + 1]; m + 1];

    for i in 1..=m {
        for j in 1..=n {
            if a[i - 1] == b[j - 1] {
                dp[i][j] = dp[i - 1][j - 1] + 1;
            } else {
                dp[i][j] = dp[i - 1][j].max(dp[i][j - 1]);
            }
        }
    }

    // Backtrack to find LCS
    let mut result = Vec::new();
    let mut i = m;
    let mut j = n;

    while i > 0 && j > 0 {
        if a[i - 1] == b[j - 1] {
            result.push((i - 1, j - 1));
            i -= 1;
            j -= 1;
        } else if dp[i - 1][j] > dp[i][j - 1] {
            i -= 1;
        } else {
            j -= 1;
        }
    }

    result.reverse();
    result
}

pub fn format_diff(diff: &[DiffLine], use_color: bool, context: usize) -> String {
    let mut output = String::new();

    // Find ranges with changes
    let mut in_change = false;
    let mut last_change_idx = 0;

    for (idx, line) in diff.iter().enumerate() {
        if line.diff_type != DiffType::Same {
            if !in_change {
                // Start of a change block - include context before
                let start = idx.saturating_sub(context);
                if start > last_change_idx && last_change_idx > 0 {
                    output.push_str(&format_separator(use_color));
                }
                for i in start..idx {
                    output.push_str(&format_diff_line(&diff[i], use_color));
                }
            }
            output.push_str(&format_diff_line(line, use_color));
            in_change = true;
            last_change_idx = idx;
        } else if in_change {
            // Check if we're within context of last change
            if idx - last_change_idx <= context {
                output.push_str(&format_diff_line(line, use_color));
            } else {
                in_change = false;
            }
        }
    }

    output
}

fn format_diff_line(line: &DiffLine, use_color: bool) -> String {
    let (prefix, color, text) = match line.diff_type {
        DiffType::Same => {
            let text = line.line_a.as_deref().unwrap_or("");
            (" ", "\x1b[0m", text)
        }
        DiffType::Added => {
            let text = line.line_b.as_deref().unwrap_or("");
            ("+", "\x1b[32m", text)
        }
        DiffType::Removed => {
            let text = line.line_a.as_deref().unwrap_or("");
            ("-", "\x1b[31m", text)
        }
        DiffType::Modified => {
            let text = line.line_b.as_deref().unwrap_or("");
            ("~", "\x1b[33m", text)
        }
    };

    if use_color {
        format!("{}{}{}\x1b[0m\n", color, prefix, text)
    } else {
        format!("{}{}\n", prefix, text)
    }
}

fn format_separator(use_color: bool) -> String {
    if use_color {
        "\x1b[38;5;245m...\x1b[0m\n".to_string()
    } else {
        "...\n".to_string()
    }
}

pub fn diff_summary(diff: &[DiffLine]) -> (usize, usize, usize) {
    let added = diff.iter().filter(|l| l.diff_type == DiffType::Added).count();
    let removed = diff.iter().filter(|l| l.diff_type == DiffType::Removed).count();
    let same = diff.iter().filter(|l| l.diff_type == DiffType::Same).count();
    (added, removed, same)
}
