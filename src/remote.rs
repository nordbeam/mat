use reqwest::blocking::Client;
use std::io;
use std::time::Duration;

/// Check if a path looks like a URL
pub fn is_url(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

/// Fetch content from a URL
pub fn fetch_url(url: &str) -> io::Result<String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("mat/0.4 (https://github.com/user/mat)")
        .build()
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

    let response = client
        .get(url)
        .send()
        .map_err(|e| {
            if e.is_timeout() {
                io::Error::new(io::ErrorKind::TimedOut, "Request timed out")
            } else if e.is_connect() {
                io::Error::new(io::ErrorKind::ConnectionRefused, "Connection failed")
            } else {
                io::Error::new(io::ErrorKind::Other, e.to_string())
            }
        })?;

    if !response.status().is_success() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("HTTP {}: {}", response.status(), url),
        ));
    }

    // Check content type - warn if not markdown
    if let Some(content_type) = response.headers().get("content-type") {
        let ct = content_type.to_str().unwrap_or("");
        if !ct.contains("text/") && !ct.contains("markdown") && !ct.contains("octet-stream") {
            eprintln!(
                "\x1b[33mWarning: Content-Type '{}' may not be markdown\x1b[0m",
                ct
            );
        }
    }

    response
        .text()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

/// Extract filename from URL for display purposes
pub fn url_filename(url: &str) -> String {
    url.rsplit('/')
        .next()
        .and_then(|s| s.split('?').next())
        .filter(|s| !s.is_empty())
        .unwrap_or("remote")
        .to_string()
}
