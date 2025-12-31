use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde::Serialize;
use serde_json;
use std::io::{self, Write};

#[derive(Debug, Serialize)]
pub struct Document {
    pub nodes: Vec<Node>,
    pub metadata: DocumentMetadata,
}

#[derive(Debug, Serialize)]
pub struct DocumentMetadata {
    pub word_count: usize,
    pub heading_count: usize,
    pub link_count: usize,
    pub image_count: usize,
    pub code_block_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub enum Node {
    Heading {
        level: u8,
        text: String,
        children: Vec<Node>,
    },
    Paragraph {
        children: Vec<Node>,
    },
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    InlineCode {
        code: String,
    },
    BlockQuote {
        children: Vec<Node>,
    },
    List {
        ordered: bool,
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    ThematicBreak,
    Link {
        url: String,
        title: Option<String>,
        text: String,
    },
    Image {
        url: String,
        alt: String,
        title: Option<String>,
    },
    Text {
        text: String,
    },
    Emphasis {
        text: String,
    },
    Strong {
        text: String,
    },
    Strikethrough {
        text: String,
    },
    SoftBreak,
    HardBreak,
    Html {
        html: String,
    },
    FootnoteReference {
        label: String,
    },
    TaskListMarker {
        checked: bool,
    },
}

#[derive(Debug, Serialize)]
pub struct ListItem {
    pub children: Vec<Node>,
}

pub fn parse_to_ast(content: &str) -> Document {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS;

    let parser = Parser::new_ext(content, options);
    let events: Vec<Event> = parser.collect();

    let mut nodes = Vec::new();
    let mut i = 0;

    while i < events.len() {
        if let Some((node, consumed)) = parse_node(&events[i..]) {
            nodes.push(node);
            i += consumed;
        } else {
            i += 1;
        }
    }

    // Compute metadata
    let metadata = compute_metadata(&nodes, content);

    Document { nodes, metadata }
}

fn parse_node(events: &[Event]) -> Option<(Node, usize)> {
    if events.is_empty() {
        return None;
    }

    match &events[0] {
        Event::Start(Tag::Heading { level, .. }) => {
            let level_num = match level {
                HeadingLevel::H1 => 1,
                HeadingLevel::H2 => 2,
                HeadingLevel::H3 => 3,
                HeadingLevel::H4 => 4,
                HeadingLevel::H5 => 5,
                HeadingLevel::H6 => 6,
            };
            let (text, children, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::Heading(_))));
            Some((
                Node::Heading {
                    level: level_num,
                    text,
                    children,
                },
                consumed,
            ))
        }

        Event::Start(Tag::Paragraph) => {
            let (text, children, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::Paragraph)));
            Some((Node::Paragraph { children }, consumed))
        }

        Event::Start(Tag::CodeBlock(kind)) => {
            let language = match kind {
                CodeBlockKind::Fenced(lang) if !lang.is_empty() => Some(lang.to_string()),
                _ => None,
            };
            let (code, _, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::CodeBlock)));
            Some((Node::CodeBlock { language, code }, consumed))
        }

        Event::Start(Tag::BlockQuote(_)) => {
            let (_, children, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::BlockQuote(_))));
            Some((Node::BlockQuote { children }, consumed))
        }

        Event::Start(Tag::List(start)) => {
            let ordered = start.is_some();
            let start_num = *start;
            let (_, items, consumed) = collect_list_items(events);
            let list_items = items.into_iter().map(|children| ListItem { children }).collect();
            Some((
                Node::List {
                    ordered,
                    start: start_num,
                    items: list_items,
                },
                consumed,
            ))
        }

        Event::Start(Tag::Link { dest_url, title, .. }) => {
            let (text, _, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::Link)));
            Some((
                Node::Link {
                    url: dest_url.to_string(),
                    title: if title.is_empty() { None } else { Some(title.to_string()) },
                    text,
                },
                consumed,
            ))
        }

        Event::Start(Tag::Image { dest_url, title, .. }) => {
            let (alt, _, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::Image)));
            Some((
                Node::Image {
                    url: dest_url.to_string(),
                    alt,
                    title: if title.is_empty() { None } else { Some(title.to_string()) },
                },
                consumed,
            ))
        }

        Event::Start(Tag::Emphasis) => {
            let (text, _, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::Emphasis)));
            Some((Node::Emphasis { text }, consumed))
        }

        Event::Start(Tag::Strong) => {
            let (text, _, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::Strong)));
            Some((Node::Strong { text }, consumed))
        }

        Event::Start(Tag::Strikethrough) => {
            let (text, _, consumed) = collect_until_end(events, |e| matches!(e, Event::End(TagEnd::Strikethrough)));
            Some((Node::Strikethrough { text }, consumed))
        }

        Event::Code(code) => Some((Node::InlineCode { code: code.to_string() }, 1)),

        Event::Text(text) => Some((Node::Text { text: text.to_string() }, 1)),

        Event::Html(html) => Some((Node::Html { html: html.to_string() }, 1)),

        Event::SoftBreak => Some((Node::SoftBreak, 1)),

        Event::HardBreak => Some((Node::HardBreak, 1)),

        Event::Rule => Some((Node::ThematicBreak, 1)),

        Event::TaskListMarker(checked) => Some((Node::TaskListMarker { checked: *checked }, 1)),

        Event::FootnoteReference(label) => Some((
            Node::FootnoteReference { label: label.to_string() },
            1,
        )),

        _ => None,
    }
}

fn collect_until_end<F>(events: &[Event], is_end: F) -> (String, Vec<Node>, usize)
where
    F: Fn(&Event) -> bool,
{
    let mut text = String::new();
    let mut children = Vec::new();
    let mut i = 1; // Skip the start event

    while i < events.len() {
        if is_end(&events[i]) {
            return (text, children, i + 1);
        }

        match &events[i] {
            Event::Text(t) | Event::Code(t) => {
                text.push_str(t);
                i += 1;
            }
            _ => {
                if let Some((node, consumed)) = parse_node(&events[i..]) {
                    children.push(node);
                    i += consumed;
                } else {
                    i += 1;
                }
            }
        }
    }

    (text, children, events.len())
}

fn collect_list_items(events: &[Event]) -> (String, Vec<Vec<Node>>, usize) {
    let mut items = Vec::new();
    let mut current_item = Vec::new();
    let mut i = 1; // Skip the start List event
    let mut depth = 1;

    while i < events.len() {
        match &events[i] {
            Event::Start(Tag::List(_)) => {
                depth += 1;
                i += 1;
            }
            Event::End(TagEnd::List(_)) => {
                depth -= 1;
                if depth == 0 {
                    if !current_item.is_empty() {
                        items.push(current_item);
                    }
                    return (String::new(), items, i + 1);
                }
                i += 1;
            }
            Event::Start(Tag::Item) => {
                current_item = Vec::new();
                i += 1;
            }
            Event::End(TagEnd::Item) => {
                items.push(std::mem::take(&mut current_item));
                i += 1;
            }
            _ => {
                if let Some((node, consumed)) = parse_node(&events[i..]) {
                    current_item.push(node);
                    i += consumed;
                } else {
                    i += 1;
                }
            }
        }
    }

    (String::new(), items, events.len())
}

fn compute_metadata(nodes: &[Node], content: &str) -> DocumentMetadata {
    let mut word_count = 0;
    let mut heading_count = 0;
    let mut link_count = 0;
    let mut image_count = 0;
    let mut code_block_count = 0;

    fn count_node(node: &Node, wc: &mut usize, hc: &mut usize, lc: &mut usize, ic: &mut usize, cc: &mut usize) {
        match node {
            Node::Heading { children, text, .. } => {
                *hc += 1;
                *wc += text.split_whitespace().count();
                for child in children {
                    count_node(child, wc, hc, lc, ic, cc);
                }
            }
            Node::Paragraph { children } | Node::BlockQuote { children } => {
                for child in children {
                    count_node(child, wc, hc, lc, ic, cc);
                }
            }
            Node::CodeBlock { .. } => *cc += 1,
            Node::Link { text, .. } => {
                *lc += 1;
                *wc += text.split_whitespace().count();
            }
            Node::Image { .. } => *ic += 1,
            Node::Text { text } | Node::Emphasis { text } | Node::Strong { text } => {
                *wc += text.split_whitespace().count();
            }
            Node::List { items, .. } => {
                for item in items {
                    for child in &item.children {
                        count_node(child, wc, hc, lc, ic, cc);
                    }
                }
            }
            _ => {}
        }
    }

    for node in nodes {
        count_node(node, &mut word_count, &mut heading_count, &mut link_count, &mut image_count, &mut code_block_count);
    }

    DocumentMetadata {
        word_count,
        heading_count,
        link_count,
        image_count,
        code_block_count,
    }
}

pub fn to_json(content: &str, pretty: bool) -> io::Result<String> {
    let ast = parse_to_ast(content);

    if pretty {
        serde_json::to_string_pretty(&ast)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))
    } else {
        serde_json::to_string(&ast)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))
    }
}
