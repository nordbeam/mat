use std::io;
use std::process::Command;

/// Read a file from git at a specific revision
/// Format: "HEAD:path/to/file.md" or "abc123:file.md"
pub fn read_git_file(spec: &str) -> io::Result<String> {
    // Validate format
    if !spec.contains(':') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Git spec must be in format 'ref:path' (e.g., 'HEAD:README.md')",
        ));
    }

    let output = Command::new("git")
        .args(["show", spec])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("git show failed: {}", stderr.trim()),
        ));
    }

    String::from_utf8(output.stdout).map_err(|e| {
        io::Error::new(io::ErrorKind::InvalidData, format!("Invalid UTF-8: {}", e))
    })
}

/// Check if we're in a git repository
pub fn is_git_repo() -> bool {
    Command::new("git")
        .args(["rev-parse", "--git-dir"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Parse a git file spec, returning (ref, path)
pub fn parse_git_spec(spec: &str) -> Option<(&str, &str)> {
    spec.split_once(':')
}
