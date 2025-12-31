use pulldown_cmark::{html, Options, Parser};

pub fn to_html(content: &str, standalone: bool, title: Option<&str>) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS;

    let parser = Parser::new_ext(content, options);

    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);

    if standalone {
        let title = title.unwrap_or("Document");
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{}</title>
    <style>
        :root {{
            --bg: #1a1a2e;
            --text: #eaeaea;
            --heading: #88c0d0;
            --link: #5e81ac;
            --code-bg: #16213e;
            --border: #4c566a;
        }}
        @media (prefers-color-scheme: light) {{
            :root {{
                --bg: #ffffff;
                --text: #24292e;
                --heading: #0366d6;
                --link: #0366d6;
                --code-bg: #f6f8fa;
                --border: #e1e4e8;
            }}
        }}
        body {{
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
            line-height: 1.6;
            max-width: 800px;
            margin: 0 auto;
            padding: 2rem;
            background: var(--bg);
            color: var(--text);
        }}
        h1, h2, h3, h4, h5, h6 {{
            color: var(--heading);
            margin-top: 1.5em;
        }}
        h1 {{ border-bottom: 2px solid var(--border); padding-bottom: 0.3em; }}
        h2 {{ border-bottom: 1px solid var(--border); padding-bottom: 0.3em; }}
        a {{ color: var(--link); text-decoration: none; }}
        a:hover {{ text-decoration: underline; }}
        code {{
            background: var(--code-bg);
            padding: 0.2em 0.4em;
            border-radius: 3px;
            font-family: 'SFMono-Regular', Consolas, monospace;
            font-size: 0.9em;
        }}
        pre {{
            background: var(--code-bg);
            padding: 1em;
            border-radius: 6px;
            overflow-x: auto;
        }}
        pre code {{
            background: none;
            padding: 0;
        }}
        blockquote {{
            border-left: 4px solid var(--border);
            margin: 0;
            padding-left: 1em;
            color: #6a737d;
        }}
        table {{
            border-collapse: collapse;
            width: 100%;
            margin: 1em 0;
        }}
        th, td {{
            border: 1px solid var(--border);
            padding: 0.5em 1em;
            text-align: left;
        }}
        th {{
            background: var(--code-bg);
        }}
        img {{
            max-width: 100%;
            height: auto;
        }}
        hr {{
            border: none;
            border-top: 1px solid var(--border);
            margin: 2em 0;
        }}
        ul, ol {{
            padding-left: 2em;
        }}
        li {{
            margin: 0.25em 0;
        }}
        input[type="checkbox"] {{
            margin-right: 0.5em;
        }}
    </style>
</head>
<body>
{}
</body>
</html>"#,
            escape_html(title),
            html_output
        )
    } else {
        html_output
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
