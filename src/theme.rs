use crossterm::style::Color;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use termimad::MadSkin;

#[derive(Debug, Deserialize, Clone)]
#[allow(dead_code)]
pub struct ThemeColors {
    pub text: Option<String>,
    pub bold: Option<String>,
    pub italic: Option<String>,
    pub strikeout: Option<String>,
    pub heading1: Option<String>,
    pub heading2: Option<String>,
    pub heading3: Option<String>,
    pub heading4: Option<String>,
    pub code_block_bg: Option<String>,
    pub code_block_fg: Option<String>,
    pub inline_code_bg: Option<String>,
    pub inline_code_fg: Option<String>,
    pub link: Option<String>,
    pub blockquote: Option<String>,
    pub blockquote_marker: Option<String>,
    pub table_border: Option<String>,
    pub bullet: Option<String>,
    pub hr: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ThemeFile {
    pub meta: Option<ThemeMeta>,
    pub colors: ThemeColors,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(dead_code)]
pub struct ThemeMeta {
    pub name: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct Theme {
    pub name: String,
    pub colors: ThemeColors,
}

impl Theme {
    pub fn builtin(name: &str) -> Option<Self> {
        let colors = match name {
            "default" => ThemeColors::default(),
            "light" => ThemeColors::light(),
            "dark" => ThemeColors::dark(),
            "dracula" => ThemeColors::dracula(),
            "nord" => ThemeColors::nord(),
            "gruvbox" => ThemeColors::gruvbox(),
            _ => return None,
        };
        Some(Self {
            name: name.to_string(),
            colors,
        })
    }

    pub fn from_file(path: &PathBuf) -> Option<Self> {
        let content = fs::read_to_string(path).ok()?;
        let theme_file: ThemeFile = toml::from_str(&content).ok()?;
        let name = theme_file
            .meta
            .as_ref()
            .and_then(|m| m.name.clone())
            .unwrap_or_else(|| {
                path.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "custom".to_string())
            });
        Some(Self {
            name,
            colors: theme_file.colors,
        })
    }

    pub fn load(name: &str, themes_dir: Option<PathBuf>) -> Self {
        // Try built-in first
        if let Some(theme) = Self::builtin(name) {
            return theme;
        }

        // Try custom theme file
        if let Some(dir) = themes_dir {
            let path = dir.join(format!("{}.toml", name));
            if let Some(theme) = Self::from_file(&path) {
                return theme;
            }
        }

        // Fall back to default
        Self::builtin("default").unwrap()
    }

    pub fn list_available(themes_dir: Option<PathBuf>) -> Vec<String> {
        let mut themes = vec![
            "default".to_string(),
            "light".to_string(),
            "dark".to_string(),
            "dracula".to_string(),
            "nord".to_string(),
            "gruvbox".to_string(),
        ];

        if let Some(dir) = themes_dir {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.extension().is_some_and(|ext| ext == "toml") {
                        if let Some(name) = path.file_stem() {
                            let name = name.to_string_lossy().to_string();
                            if !themes.contains(&name) {
                                themes.push(name);
                            }
                        }
                    }
                }
            }
        }

        themes
    }

    pub fn to_skin(&self) -> MadSkin {
        let mut skin = MadSkin::default();
        let c = &self.colors;

        if let Some(ref color) = c.text {
            if let Some(col) = parse_color(color) {
                skin.paragraph.set_fg(col);
            }
        }

        if let Some(ref color) = c.bold {
            if let Some(col) = parse_color(color) {
                skin.bold.set_fg(col);
            }
        }

        if let Some(ref color) = c.italic {
            if let Some(col) = parse_color(color) {
                skin.italic.set_fg(col);
            }
        }

        if let Some(ref color) = c.strikeout {
            if let Some(col) = parse_color(color) {
                skin.strikeout.set_fg(col);
            }
        }

        // Headings
        if let Some(ref color) = c.heading1 {
            if let Some(col) = parse_color(color) {
                skin.headers[0].set_fg(col);
            }
        }
        if let Some(ref color) = c.heading2 {
            if let Some(col) = parse_color(color) {
                skin.headers[1].set_fg(col);
            }
        }
        if let Some(ref color) = c.heading3 {
            if let Some(col) = parse_color(color) {
                skin.headers[2].set_fg(col);
            }
        }
        if let Some(ref color) = c.heading4 {
            if let Some(col) = parse_color(color) {
                for i in 3..skin.headers.len() {
                    skin.headers[i].set_fg(col);
                }
            }
        }

        // Inline code
        if let Some(ref color) = c.inline_code_fg {
            if let Some(col) = parse_color(color) {
                skin.inline_code.set_fg(col);
            }
        }
        if let Some(ref color) = c.inline_code_bg {
            if let Some(col) = parse_color(color) {
                skin.inline_code.set_bg(col);
            }
        }

        // Code blocks
        if let Some(ref color) = c.code_block_fg {
            if let Some(col) = parse_color(color) {
                skin.code_block.set_fg(col);
            }
        }
        if let Some(ref color) = c.code_block_bg {
            if let Some(col) = parse_color(color) {
                skin.code_block.set_bg(col);
            }
        }

        // Blockquote
        if let Some(ref color) = c.blockquote {
            if let Some(col) = parse_color(color) {
                skin.quote_mark.set_fg(col);
            }
        }

        // Horizontal rule
        if let Some(ref color) = c.hr {
            if let Some(col) = parse_color(color) {
                skin.horizontal_rule.set_fg(col);
            }
        }

        // Bullet points
        if let Some(ref color) = c.bullet {
            if let Some(col) = parse_color(color) {
                skin.bullet.set_fg(col);
            }
        }

        // Table
        if let Some(ref color) = c.table_border {
            if let Some(col) = parse_color(color) {
                skin.table.set_fg(col);
            }
        }

        skin
    }
}

impl ThemeColors {
    pub fn default() -> Self {
        Self {
            text: None,
            bold: Some("#ffffff".to_string()),
            italic: Some("#88c0d0".to_string()),
            strikeout: Some("#666666".to_string()),
            heading1: Some("#81a1c1".to_string()),
            heading2: Some("#88c0d0".to_string()),
            heading3: Some("#8fbcbb".to_string()),
            heading4: Some("#a3be8c".to_string()),
            code_block_bg: Some("#2e3440".to_string()),
            code_block_fg: Some("#d8dee9".to_string()),
            inline_code_bg: Some("#3b4252".to_string()),
            inline_code_fg: Some("#d8dee9".to_string()),
            link: Some("#5e81ac".to_string()),
            blockquote: Some("#616e88".to_string()),
            blockquote_marker: Some("#4c566a".to_string()),
            table_border: Some("#4c566a".to_string()),
            bullet: Some("#81a1c1".to_string()),
            hr: Some("#4c566a".to_string()),
        }
    }

    pub fn light() -> Self {
        Self {
            text: Some("#24292e".to_string()),
            bold: Some("#1a1a1a".to_string()),
            italic: Some("#6f42c1".to_string()),
            strikeout: Some("#999999".to_string()),
            heading1: Some("#0366d6".to_string()),
            heading2: Some("#22863a".to_string()),
            heading3: Some("#6f42c1".to_string()),
            heading4: Some("#e36209".to_string()),
            code_block_bg: Some("#f6f8fa".to_string()),
            code_block_fg: Some("#24292e".to_string()),
            inline_code_bg: Some("#f3f4f6".to_string()),
            inline_code_fg: Some("#c7254e".to_string()),
            link: Some("#0366d6".to_string()),
            blockquote: Some("#6a737d".to_string()),
            blockquote_marker: Some("#dfe2e5".to_string()),
            table_border: Some("#dfe2e5".to_string()),
            bullet: Some("#0366d6".to_string()),
            hr: Some("#e1e4e8".to_string()),
        }
    }

    pub fn dark() -> Self {
        Self {
            text: Some("#c9d1d9".to_string()),
            bold: Some("#ffffff".to_string()),
            italic: Some("#a5d6ff".to_string()),
            strikeout: Some("#6e7681".to_string()),
            heading1: Some("#58a6ff".to_string()),
            heading2: Some("#3fb950".to_string()),
            heading3: Some("#d2a8ff".to_string()),
            heading4: Some("#f0883e".to_string()),
            code_block_bg: Some("#161b22".to_string()),
            code_block_fg: Some("#c9d1d9".to_string()),
            inline_code_bg: Some("#30363d".to_string()),
            inline_code_fg: Some("#c9d1d9".to_string()),
            link: Some("#58a6ff".to_string()),
            blockquote: Some("#8b949e".to_string()),
            blockquote_marker: Some("#3b434b".to_string()),
            table_border: Some("#30363d".to_string()),
            bullet: Some("#58a6ff".to_string()),
            hr: Some("#21262d".to_string()),
        }
    }

    pub fn dracula() -> Self {
        Self {
            text: Some("#f8f8f2".to_string()),
            bold: Some("#ff79c6".to_string()),
            italic: Some("#8be9fd".to_string()),
            strikeout: Some("#6272a4".to_string()),
            heading1: Some("#bd93f9".to_string()),
            heading2: Some("#ff79c6".to_string()),
            heading3: Some("#50fa7b".to_string()),
            heading4: Some("#ffb86c".to_string()),
            code_block_bg: Some("#282a36".to_string()),
            code_block_fg: Some("#f8f8f2".to_string()),
            inline_code_bg: Some("#44475a".to_string()),
            inline_code_fg: Some("#f8f8f2".to_string()),
            link: Some("#8be9fd".to_string()),
            blockquote: Some("#6272a4".to_string()),
            blockquote_marker: Some("#44475a".to_string()),
            table_border: Some("#44475a".to_string()),
            bullet: Some("#bd93f9".to_string()),
            hr: Some("#44475a".to_string()),
        }
    }

    pub fn nord() -> Self {
        Self {
            text: Some("#d8dee9".to_string()),
            bold: Some("#eceff4".to_string()),
            italic: Some("#88c0d0".to_string()),
            strikeout: Some("#4c566a".to_string()),
            heading1: Some("#81a1c1".to_string()),
            heading2: Some("#88c0d0".to_string()),
            heading3: Some("#8fbcbb".to_string()),
            heading4: Some("#a3be8c".to_string()),
            code_block_bg: Some("#2e3440".to_string()),
            code_block_fg: Some("#d8dee9".to_string()),
            inline_code_bg: Some("#3b4252".to_string()),
            inline_code_fg: Some("#d8dee9".to_string()),
            link: Some("#5e81ac".to_string()),
            blockquote: Some("#616e88".to_string()),
            blockquote_marker: Some("#4c566a".to_string()),
            table_border: Some("#4c566a".to_string()),
            bullet: Some("#81a1c1".to_string()),
            hr: Some("#4c566a".to_string()),
        }
    }

    pub fn gruvbox() -> Self {
        Self {
            text: Some("#ebdbb2".to_string()),
            bold: Some("#fe8019".to_string()),
            italic: Some("#b8bb26".to_string()),
            strikeout: Some("#665c54".to_string()),
            heading1: Some("#fb4934".to_string()),
            heading2: Some("#fabd2f".to_string()),
            heading3: Some("#b8bb26".to_string()),
            heading4: Some("#83a598".to_string()),
            code_block_bg: Some("#1d2021".to_string()),
            code_block_fg: Some("#ebdbb2".to_string()),
            inline_code_bg: Some("#3c3836".to_string()),
            inline_code_fg: Some("#ebdbb2".to_string()),
            link: Some("#83a598".to_string()),
            blockquote: Some("#928374".to_string()),
            blockquote_marker: Some("#504945".to_string()),
            table_border: Some("#504945".to_string()),
            bullet: Some("#fe8019".to_string()),
            hr: Some("#504945".to_string()),
        }
    }
}

fn parse_color(s: &str) -> Option<Color> {
    let s = s.trim();

    // Handle hex colors
    if s.starts_with('#') {
        let hex = s.trim_start_matches('#');
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(Color::Rgb { r, g, b });
        }
    }

    // Handle named colors
    match s.to_lowercase().as_str() {
        "black" => Some(Color::Black),
        "red" => Some(Color::Red),
        "green" => Some(Color::Green),
        "yellow" => Some(Color::Yellow),
        "blue" => Some(Color::Blue),
        "magenta" => Some(Color::Magenta),
        "cyan" => Some(Color::Cyan),
        "white" => Some(Color::White),
        "gray" | "grey" => Some(Color::Grey),
        "darkgray" | "darkgrey" => Some(Color::DarkGrey),
        _ => None,
    }
}
