use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum LinkStatus {
    Ok,
    Redirect(String),
    NotFound,
    Error(String),
    Skipped,
}

#[derive(Debug, Clone)]
pub struct LinkCheckResult {
    pub url: String,
    pub status: LinkStatus,
}

pub fn check_links(links: &[String], base_path: Option<&Path>) -> Vec<LinkCheckResult> {
    let mut results = Vec::new();
    let mut seen: HashMap<String, LinkStatus> = HashMap::new();

    for link in links {
        // Skip duplicates
        if let Some(status) = seen.get(link) {
            results.push(LinkCheckResult {
                url: link.clone(),
                status: status.clone(),
            });
            continue;
        }

        let status = check_single_link(link, base_path);
        seen.insert(link.clone(), status.clone());
        results.push(LinkCheckResult {
            url: link.clone(),
            status,
        });
    }

    results
}

fn check_single_link(url: &str, base_path: Option<&Path>) -> LinkStatus {
    // Skip anchors
    if url.starts_with('#') {
        return LinkStatus::Skipped;
    }

    // Skip mailto and tel links
    if url.starts_with("mailto:") || url.starts_with("tel:") {
        return LinkStatus::Skipped;
    }

    // Check if it's a URL
    if url.starts_with("http://") || url.starts_with("https://") {
        return check_http_link(url);
    }

    // It's a file path
    check_file_link(url, base_path)
}

fn check_http_link(url: &str) -> LinkStatus {
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("mat-link-checker/1.0")
        .build()
    {
        Ok(c) => c,
        Err(e) => return LinkStatus::Error(e.to_string()),
    };

    match client.head(url).send() {
        Ok(response) => {
            let status = response.status();
            if status.is_success() {
                LinkStatus::Ok
            } else if status.is_redirection() {
                if let Some(location) = response.headers().get("location") {
                    LinkStatus::Redirect(location.to_str().unwrap_or("?").to_string())
                } else {
                    LinkStatus::Redirect("?".to_string())
                }
            } else if status == reqwest::StatusCode::NOT_FOUND {
                LinkStatus::NotFound
            } else if status == reqwest::StatusCode::METHOD_NOT_ALLOWED {
                // Some servers don't allow HEAD, try GET
                match client.get(url).send() {
                    Ok(resp) => {
                        if resp.status().is_success() {
                            LinkStatus::Ok
                        } else {
                            LinkStatus::Error(format!("HTTP {}", resp.status()))
                        }
                    }
                    Err(e) => LinkStatus::Error(e.to_string()),
                }
            } else {
                LinkStatus::Error(format!("HTTP {}", status))
            }
        }
        Err(e) => {
            if e.is_timeout() {
                LinkStatus::Error("Timeout".to_string())
            } else if e.is_connect() {
                LinkStatus::Error("Connection failed".to_string())
            } else {
                LinkStatus::Error(e.to_string())
            }
        }
    }
}

fn check_file_link(path: &str, base_path: Option<&Path>) -> LinkStatus {
    // Remove anchor from path
    let path = path.split('#').next().unwrap_or(path);

    let full_path = if let Some(base) = base_path {
        if path.starts_with('/') {
            Path::new(path).to_path_buf()
        } else {
            base.join(path)
        }
    } else {
        Path::new(path).to_path_buf()
    };

    if full_path.exists() {
        LinkStatus::Ok
    } else {
        LinkStatus::NotFound
    }
}

pub fn format_link_results(results: &[LinkCheckResult], use_color: bool) -> String {
    let mut output = String::new();

    let ok_count = results.iter().filter(|r| r.status == LinkStatus::Ok).count();
    let redirect_count = results
        .iter()
        .filter(|r| matches!(r.status, LinkStatus::Redirect(_)))
        .count();
    let error_count = results
        .iter()
        .filter(|r| {
            matches!(r.status, LinkStatus::NotFound | LinkStatus::Error(_))
        })
        .count();
    let skipped_count = results
        .iter()
        .filter(|r| r.status == LinkStatus::Skipped)
        .count();

    let (ok_sym, warn_sym, err_sym, skip_sym) = if use_color {
        (
            "\x1b[32m✓\x1b[0m",
            "\x1b[33m→\x1b[0m",
            "\x1b[31m✗\x1b[0m",
            "\x1b[38;5;245m-\x1b[0m",
        )
    } else {
        ("✓", "→", "✗", "-")
    };

    for result in results {
        let (symbol, extra) = match &result.status {
            LinkStatus::Ok => (ok_sym, String::new()),
            LinkStatus::Redirect(loc) => (warn_sym, format!(" -> {}", loc)),
            LinkStatus::NotFound => (err_sym, " (not found)".to_string()),
            LinkStatus::Error(e) => (err_sym, format!(" ({})", e)),
            LinkStatus::Skipped => (skip_sym, " (skipped)".to_string()),
        };

        output.push_str(&format!("  {} {}{}\n", symbol, result.url, extra));
    }

    output.push('\n');

    let summary = format!(
        "Links: {} ok, {} redirects, {} errors, {} skipped",
        ok_count, redirect_count, error_count, skipped_count
    );

    if use_color {
        if error_count > 0 {
            output.push_str(&format!("\x1b[31m{}\x1b[0m\n", summary));
        } else if redirect_count > 0 {
            output.push_str(&format!("\x1b[33m{}\x1b[0m\n", summary));
        } else {
            output.push_str(&format!("\x1b[32m{}\x1b[0m\n", summary));
        }
    } else {
        output.push_str(&format!("{}\n", summary));
    }

    output
}
