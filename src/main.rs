mod ast;
mod config;
mod diff;
mod git;
mod html;
mod interactive;
mod links;
mod lint;
mod markdown;
mod pager;
mod remote;
mod render;
mod search;
mod slides;
mod theme;
mod watch;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};
use config::Config;
use pager::Pager;
use render::Renderer;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use theme::Theme;

#[derive(Parser)]
#[command(name = "mat")]
#[command(about = "cat for markdown - render markdown files beautifully in the terminal")]
#[command(version)]
#[command(after_help = "Examples:
  mat README.md                     Render a markdown file
  mat https://example.com/file.md   Render from URL
  mat -t dracula file.md            Use dracula theme
  mat -i file.md                    Interactive mode
  mat --slides file.md              Presentation mode
  mat --search TODO file.md         Search and highlight
  mat --toc file.md                 Show table of contents
  mat --stats file.md               Show document statistics
  mat --lint file.md                Check for issues
  mat --json file.md                Output as JSON AST
  mat diff a.md b.md                Compare two files
  mat concat *.md                   Merge multiple files")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Markdown files or URLs to display (use - for stdin)
    #[arg(default_value = "-")]
    files: Vec<String>,

    /// Theme to use (overrides config)
    #[arg(short, long)]
    theme: Option<String>,

    /// Output without any formatting
    #[arg(long)]
    plain: bool,

    /// Set terminal width (default: auto-detect)
    #[arg(short, long)]
    width: Option<usize>,

    /// Show line numbers
    #[arg(short = 'n', long)]
    line_numbers: bool,

    /// Use pager for output
    #[arg(short, long)]
    pager: bool,

    /// Don't use pager even if configured
    #[arg(long)]
    no_pager: bool,

    /// Show filename headers for multiple files
    #[arg(long)]
    file_headers: Option<bool>,

    /// Show table of contents only
    #[arg(long)]
    toc: bool,

    /// Show only a specific section (by heading name)
    #[arg(long, value_name = "HEADING")]
    section: Option<String>,

    /// Check all links in the document
    #[arg(long)]
    check_links: bool,

    /// Watch file for changes and re-render
    #[arg(long, short = 'W')]
    watch: bool,

    /// Show document statistics
    #[arg(long)]
    stats: bool,

    /// Output as HTML
    #[arg(long)]
    html: bool,

    /// Output as standalone HTML document
    #[arg(long)]
    html_standalone: bool,

    /// Show frontmatter
    #[arg(long)]
    frontmatter: bool,

    /// Interactive mode with vim-like navigation
    #[arg(short = 'i', long)]
    interactive: bool,

    /// Presentation/slide mode
    #[arg(long)]
    slides: bool,

    /// Search and highlight pattern (supports regex)
    #[arg(short = 's', long, value_name = "PATTERN")]
    search: Option<String>,

    /// Case-insensitive search (used with --search)
    #[arg(long)]
    ignore_case: bool,

    /// Context lines for search results
    #[arg(short = 'C', long, default_value = "2")]
    context: usize,

    /// Lint/check markdown for issues
    #[arg(long)]
    lint: bool,

    /// Output as JSON AST
    #[arg(long)]
    json: bool,

    /// Pretty-print JSON output
    #[arg(long)]
    json_pretty: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize config file at ~/.config/mat/config.toml
    Init,
    /// List available themes
    Themes,
    /// Show current configuration
    Config,
    /// Compare two markdown files
    Diff {
        /// First file
        file_a: String,
        /// Second file
        file_b: String,
        /// Context lines around changes
        #[arg(short, long, default_value = "3")]
        context: usize,
    },
    /// Show a file from git (e.g., HEAD:README.md)
    Show {
        /// Git ref and path (e.g., HEAD:README.md, main~2:docs/api.md)
        spec: String,
    },
    /// Concatenate multiple markdown files
    Concat {
        /// Files to concatenate
        #[arg(required = true)]
        files: Vec<String>,
        /// Add separator between files
        #[arg(long, default_value = "true")]
        separator: bool,
    },
    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: Shell,
    },
}

fn main() {
    if let Err(e) = run() {
        eprintln!("mat: {}", e);
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let cli = Cli::parse();

    // Handle subcommands
    if let Some(ref cmd) = cli.command {
        return match cmd {
            Commands::Init => cmd_init(),
            Commands::Themes => cmd_themes(),
            Commands::Config => cmd_config(),
            Commands::Diff { file_a, file_b, context } => cmd_diff(file_a, file_b, *context),
            Commands::Show { spec } => cmd_show(spec, &cli),
            Commands::Concat { files, separator } => cmd_concat(files, *separator),
            Commands::Completions { shell } => cmd_completions(*shell),
        };
    }

    // Load config
    let mut config = Config::load();

    // CLI overrides
    if let Some(width) = cli.width {
        config.width = Some(width);
    }
    if cli.line_numbers {
        config.line_numbers = true;
    }
    if cli.pager {
        config.pager = true;
    }
    if cli.no_pager {
        config.pager = false;
    }
    if let Some(headers) = cli.file_headers {
        config.file_headers = headers;
    }

    // Determine theme
    let theme_name = cli
        .theme
        .clone()
        .or_else(|| std::env::var("MAT_THEME").ok())
        .unwrap_or_else(|| {
            if config.theme.is_empty() {
                "default".to_string()
            } else {
                config.theme.clone()
            }
        });

    let theme = Theme::load(&theme_name, Config::themes_dir());

    // Handle interactive mode
    if cli.interactive {
        if cli.files.len() != 1 || cli.files[0] == "-" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Interactive mode requires exactly one file",
            ));
        }
        return cmd_interactive(&cli.files[0], &config, &theme);
    }

    // Handle slides mode
    if cli.slides {
        if cli.files.len() != 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Slides mode requires exactly one file",
            ));
        }
        return cmd_slides(&cli.files[0], config, theme);
    }

    // Handle watch mode
    if cli.watch {
        if cli.files.len() != 1 || cli.files[0] == "-" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Watch mode requires exactly one file (not stdin or URL)",
            ));
        }
        if remote::is_url(&cli.files[0]) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Watch mode does not support URLs",
            ));
        }
        return cmd_watch(&PathBuf::from(&cli.files[0]), &config, &theme, &cli);
    }

    // Check if we should show file headers
    let show_headers = if cli.files.len() > 1 {
        cli.file_headers.unwrap_or(config.file_headers)
    } else {
        false
    };

    // Disable pager for certain modes
    let use_pager = config.pager
        && !cli.plain
        && !cli.html
        && !cli.html_standalone
        && !cli.stats
        && !cli.toc
        && !cli.json
        && !cli.lint
        && cli.search.is_none();

    // Set up pager
    let pager = Pager::new(use_pager);

    pager.run(|writer| {
        let renderer = Renderer::new(config.clone(), theme.clone());

        for (i, file) in cli.files.iter().enumerate() {
            // Add separator between files
            if i > 0 {
                writeln!(writer)?;
            }

            // Read content (supports URLs)
            let content = read_content(file)?;
            let parsed = markdown::parse(&content);

            // Determine display name
            let display_name = if remote::is_url(file) {
                remote::url_filename(file)
            } else if file == "-" {
                "stdin".to_string()
            } else {
                file.clone()
            };

            // Handle JSON output
            if cli.json || cli.json_pretty {
                let json = ast::to_json(&content, cli.json_pretty)?;
                writeln!(writer, "{}", json)?;
                continue;
            }

            // Handle lint mode
            if cli.lint {
                if show_headers {
                    writeln!(writer, "\x1b[1;38;5;81m{}:\x1b[0m", display_name)?;
                }
                let result = lint::lint(&content);
                let output = lint::format_lint_results(&result, !cli.plain);
                write!(writer, "{}", output)?;
                continue;
            }

            // Handle search mode
            if let Some(ref pattern) = cli.search {
                if show_headers {
                    writeln!(writer, "\x1b[1;38;5;81m{}:\x1b[0m", display_name)?;
                }
                let match_count = search::search_with_context(
                    &content,
                    pattern,
                    cli.context,
                    cli.ignore_case,
                    !cli.plain,
                    writer,
                )?;
                writeln!(writer)?;
                let summary = search::format_search_summary(pattern, match_count, match_count, !cli.plain);
                writeln!(writer, "{}", summary)?;
                continue;
            }

            // Handle TOC
            if cli.toc {
                if show_headers {
                    writeln!(writer, "\x1b[1;38;5;81m{}:\x1b[0m", display_name)?;
                }
                let toc_output = markdown::format_toc(&parsed.toc, !cli.plain);
                write!(writer, "{}", toc_output)?;
                continue;
            }

            // Handle stats
            if cli.stats {
                if show_headers {
                    writeln!(writer, "\x1b[1;38;5;81m{}:\x1b[0m", display_name)?;
                }
                let stats = markdown::compute_stats(&content);
                let stats_output = markdown::format_stats(&stats, !cli.plain);
                write!(writer, "{}", stats_output)?;
                continue;
            }

            // Handle link checking
            if cli.check_links {
                if show_headers {
                    writeln!(writer, "\x1b[1;38;5;81m{}:\x1b[0m", display_name)?;
                }
                let base_path = if remote::is_url(file) {
                    None
                } else {
                    PathBuf::from(file).parent().map(|p| p.to_path_buf())
                };
                let all_links: Vec<String> = parsed
                    .links
                    .into_iter()
                    .chain(parsed.images.into_iter())
                    .collect();
                let results = links::check_links(&all_links, base_path.as_ref().map(|p| p.as_path()));
                let output = links::format_link_results(&results, !cli.plain);
                write!(writer, "{}", output)?;
                continue;
            }

            // Handle frontmatter
            if cli.frontmatter {
                if let Some(fm) = &parsed.frontmatter {
                    if !cli.plain {
                        writeln!(writer, "\x1b[38;5;245m---\x1b[0m")?;
                    } else {
                        writeln!(writer, "---")?;
                    }
                    for (key, value) in &fm.fields {
                        if !cli.plain {
                            writeln!(writer, "\x1b[38;5;81m{}\x1b[0m: {}", key, value)?;
                        } else {
                            writeln!(writer, "{}: {}", key, value)?;
                        }
                    }
                    if !cli.plain {
                        writeln!(writer, "\x1b[38;5;245m---\x1b[0m")?;
                    } else {
                        writeln!(writer, "---")?;
                    }
                } else {
                    writeln!(writer, "(no frontmatter)")?;
                }
                continue;
            }

            // Handle HTML export
            if cli.html || cli.html_standalone {
                let title = parsed
                    .frontmatter
                    .as_ref()
                    .and_then(|fm| fm.fields.get("title"))
                    .map(|s| s.as_str());
                let html_output = html::to_html(&parsed.content, cli.html_standalone, title);
                write!(writer, "{}", html_output)?;
                continue;
            }

            // Handle section filtering
            let display_content = if let Some(ref section_name) = cli.section {
                match markdown::extract_section(&content, section_name) {
                    Some(section) => section,
                    None => {
                        return Err(io::Error::new(
                            io::ErrorKind::NotFound,
                            format!("Section '{}' not found", section_name),
                        ));
                    }
                }
            } else {
                parsed.content
            };

            // Render based on mode
            if cli.plain {
                if config.line_numbers || cli.line_numbers {
                    Renderer::render_with_line_numbers(&display_content, writer)?;
                } else {
                    Renderer::render_plain(&display_content, writer)?;
                }
            } else {
                if show_headers {
                    renderer.render_file_header(&display_name, writer)?;
                }
                renderer.render(&display_content, writer)?;
            }
        }

        Ok(())
    })
}

fn read_content(path: &str) -> io::Result<String> {
    if path == "-" {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf)?;
        Ok(buf)
    } else if remote::is_url(path) {
        remote::fetch_url(path)
    } else {
        fs::read_to_string(path).map_err(|e| {
            io::Error::new(e.kind(), format!("{}: {}", path, e))
        })
    }
}

fn cmd_init() -> io::Result<()> {
    let path = Config::init()?;
    println!("Created config at: {}", path.display());

    if let Some(themes_dir) = Config::themes_dir() {
        println!("Custom themes directory: {}", themes_dir.display());
    }

    println!("\nEdit the config file to customize mat.");
    Ok(())
}

fn cmd_themes() -> io::Result<()> {
    let themes = Theme::list_available(Config::themes_dir());

    println!("Available themes:\n");

    let builtins = ["default", "light", "dark", "dracula", "nord", "gruvbox"];

    println!("Built-in:");
    for name in &builtins {
        let marker = if *name == "default" { " (default)" } else { "" };
        println!("  {}{}", name, marker);
    }

    let custom: Vec<_> = themes
        .iter()
        .filter(|t| !builtins.contains(&t.as_str()))
        .collect();

    if !custom.is_empty() {
        println!("\nCustom:");
        for name in custom {
            println!("  {}", name);
        }
    }

    println!("\nUse: mat -t <theme> file.md");
    println!("Or set in config: ~/.config/mat/config.toml");

    Ok(())
}

fn cmd_config() -> io::Result<()> {
    if let Some(path) = Config::config_path() {
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            println!("# {}\n", path.display());
            println!("{}", content);
        } else {
            println!("No config file found at: {}", path.display());
            println!("\nRun 'mat init' to create one.");
        }
    } else {
        println!("Could not determine config path.");
    }

    Ok(())
}

fn cmd_diff(file_a: &str, file_b: &str, context: usize) -> io::Result<()> {
    let content_a = read_content(file_a)?;
    let content_b = read_content(file_b)?;

    let diff_result = diff::diff_lines(&content_a, &content_b);
    let (added, removed, _same) = diff::diff_summary(&diff_result);

    println!(
        "\x1b[1mComparing:\x1b[0m {} \x1b[38;5;245mvs\x1b[0m {}",
        file_a, file_b
    );
    println!(
        "\x1b[32m+{} additions\x1b[0m  \x1b[31m-{} deletions\x1b[0m\n",
        added, removed
    );

    let output = diff::format_diff(&diff_result, true, context);
    print!("{}", output);

    Ok(())
}

fn cmd_show(spec: &str, cli: &Cli) -> io::Result<()> {
    let content = git::read_git_file(spec)?;

    let config = Config::load();
    let theme_name = cli
        .theme
        .clone()
        .or_else(|| std::env::var("MAT_THEME").ok())
        .unwrap_or_else(|| {
            if config.theme.is_empty() {
                "default".to_string()
            } else {
                config.theme.clone()
            }
        });
    let theme = Theme::load(&theme_name, Config::themes_dir());

    let renderer = Renderer::new(config, theme);
    let mut stdout = io::stdout();

    if cli.plain {
        Renderer::render_plain(&content, &mut stdout)?;
    } else {
        renderer.render(&content, &mut stdout)?;
    }

    Ok(())
}

fn cmd_concat(files: &[String], separator: bool) -> io::Result<()> {
    let mut stdout = io::stdout();

    for (i, file) in files.iter().enumerate() {
        if i > 0 && separator {
            writeln!(stdout, "\n---\n")?;
        }

        let content = read_content(file)?;
        write!(stdout, "{}", content)?;

        // Ensure newline at end
        if !content.ends_with('\n') {
            writeln!(stdout)?;
        }
    }

    Ok(())
}

fn cmd_completions(shell: Shell) -> io::Result<()> {
    let mut cmd = Cli::command();
    let name = cmd.get_name().to_string();
    generate(shell, &mut cmd, name, &mut io::stdout());
    Ok(())
}

fn cmd_interactive(path: &str, config: &Config, theme: &Theme) -> io::Result<()> {
    let content = read_content(path)?;
    let renderer = Renderer::new(config.clone(), theme.clone());

    let mut rendered = Vec::new();
    renderer.render(&content, &mut rendered)?;
    let rendered_str = String::from_utf8_lossy(&rendered).to_string();

    let filename = if remote::is_url(path) {
        remote::url_filename(path)
    } else {
        path.to_string()
    };

    let mut viewer = interactive::InteractiveViewer::new(content, rendered_str, filename);
    viewer.run()
}

fn cmd_slides(path: &str, config: Config, theme: Theme) -> io::Result<()> {
    let content = read_content(path)?;
    let mut show = slides::SlideShow::new(&content, config, theme);
    show.run()
}

fn cmd_watch(path: &PathBuf, config: &Config, theme: &Theme, cli: &Cli) -> io::Result<()> {
    let renderer = Renderer::new(config.clone(), theme.clone());
    let plain = cli.plain;
    let show_toc = cli.toc;
    let show_stats = cli.stats;
    let section = cli.section.clone();

    watch::watch_file(path, || {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error reading file: {}", e);
                return true;
            }
        };

        let mut stdout = io::stdout();

        if show_toc {
            let parsed = markdown::parse(&content);
            let toc = markdown::format_toc(&parsed.toc, !plain);
            let _ = write!(stdout, "{}", toc);
        } else if show_stats {
            let stats = markdown::compute_stats(&content);
            let output = markdown::format_stats(&stats, !plain);
            let _ = write!(stdout, "{}", output);
        } else {
            let display_content = if let Some(ref sec) = section {
                markdown::extract_section(&content, sec).unwrap_or_else(|| content.clone())
            } else {
                content
            };

            if plain {
                let _ = Renderer::render_plain(&display_content, &mut stdout);
            } else {
                let _ = renderer.render(&display_content, &mut stdout);
            }
        }

        let _ = writeln!(stdout, "\n\x1b[38;5;245m[{}]\x1b[0m", chrono_lite());

        true
    })
    .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))
}

fn chrono_lite() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    let secs = secs % 60;
    format!("{:02}:{:02}:{:02}", hours, mins, secs)
}
