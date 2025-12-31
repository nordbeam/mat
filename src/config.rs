use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub width: Option<usize>,
    pub pager: bool,
    pub line_numbers: bool,
    pub file_headers: bool,
    pub code: CodeConfig,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct CodeConfig {
    pub syntax_highlighting: bool,
    pub line_numbers: bool,
    pub theme: String,
}

impl Default for CodeConfig {
    fn default() -> Self {
        Self {
            syntax_highlighting: true,
            line_numbers: false,
            theme: "base16-ocean.dark".to_string(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        if let Some(path) = Self::config_path() {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Ok(config) = toml::from_str(&content) {
                        return config;
                    }
                }
            }
        }
        Self::default()
    }

    pub fn config_dir() -> Option<PathBuf> {
        dirs::config_dir().map(|p| p.join("mat"))
    }

    pub fn config_path() -> Option<PathBuf> {
        Self::config_dir().map(|p| p.join("config.toml"))
    }

    pub fn themes_dir() -> Option<PathBuf> {
        Self::config_dir().map(|p| p.join("themes"))
    }

    pub fn default_config_content() -> &'static str {
        r#"# mat configuration file

# Theme for markdown rendering
# Built-in: default, light, dark, dracula, nord, gruvbox
theme = "default"

# Terminal width (null = auto-detect)
# width = 100

# Use pager for long content
pager = false

# Show line numbers
line_numbers = false

# Show filename headers when viewing multiple files
file_headers = true

[code]
# Syntax highlighting in code blocks
syntax_highlighting = true

# Line numbers in code blocks
line_numbers = false

# Syntax theme (syntect themes)
# Options: base16-ocean.dark, base16-eighties.dark, base16-mocha.dark,
#          base16-ocean.light, InspiredGitHub, Solarized (dark), Solarized (light)
theme = "base16-ocean.dark"
"#
    }

    pub fn init() -> std::io::Result<PathBuf> {
        let config_dir = Self::config_dir()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "Could not find config directory"))?;

        fs::create_dir_all(&config_dir)?;

        let themes_dir = config_dir.join("themes");
        fs::create_dir_all(&themes_dir)?;

        let config_path = config_dir.join("config.toml");
        if !config_path.exists() {
            fs::write(&config_path, Self::default_config_content())?;
        }

        Ok(config_path)
    }
}
