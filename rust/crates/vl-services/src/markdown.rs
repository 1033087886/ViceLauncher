//! The markdown subset release notes use (`Controls/Markdown.cs`): headings, bullets,
//! numbers, quotes, fenced code, tables, bold, italics, inline code and links.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    Bullet,
    Numbered,
    Quote,
    Code,
    Rule,
    Table,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub text: String,
    pub number: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineKind {
    Text,
    Bold,
    Italic,
    Code,
    Link(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineRun {
    pub kind: InlineKind,
    pub text: String,
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.*)$").unwrap());
static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*[-*+]\s+(.*)$").unwrap());
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(\d+)[.)]\s+(.*)$").unwrap());
static QUOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^>\s?(.*)$").unwrap());
static TABLE_RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\s|:-]+$").unwrap());
static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[a-zA-Z/][^>]*>").unwrap());
static HTML_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)<a\s+[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#).unwrap());
static HTML_STRONG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<strong>(.*?)</strong>").unwrap());
static HTML_IMG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<img[^>]*>").unwrap());
static HTML_BR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
static HTML_P: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</?p[^>]*>").unwrap());
static HTML_ANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<[^>]+>").unwrap());

pub fn parse(markdown: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    if markdown.trim().is_empty() {
        return blocks;
    }
    let normalized = markdown.replace("\r\n", "\n").replace('\r', "\n");
    let mut code = String::new();
    let mut in_code = false;
    let mut last: Option<usize> = None;
    let mut blank = true;

    let flush_code = |code: &mut String, blocks: &mut Vec<Block>, last: &mut Option<usize>| {
        if code.is_empty() {
            return;
        }
        blocks.push(Block {
            kind: BlockKind::Code,
            text: code.trim_end_matches('\n').to_owned(),
            number: 0,
        });
        *last = Some(blocks.len() - 1);
        code.clear();
    };

    for raw in normalized.split('\n') {
        let raw_line = raw.trim_end();
        let mut line = raw_line.to_owned();
        let mut trimmed = raw_line.trim_start().to_owned();

        if trimmed.starts_with("```") {
            if in_code {
                flush_code(&mut code, &mut blocks, &mut last);
                in_code = false;
            } else {
                in_code = true;
                code.clear();
            }
            blank = false;
            continue;
        }
        if in_code {
            code.push_str(&line);
            code.push('\n');
            continue;
        }
        if trimmed.is_empty() {
            blank = true;
            continue;
        }

        // The release notes open with a small HTML header (logo, links); draw its text, not tags.
        if HTML_TAG.is_match(&trimmed) {
            let cleaned = clean_html(&trimmed);
            if cleaned.is_empty() {
                blank = true;
                continue;
            }
            line = cleaned.clone();
            trimmed = cleaned;
        }

        if trimmed.chars().count() >= 3 && trimmed.chars().all(|ch| matches!(ch, '-' | '*' | '_')) {
            blocks.push(Block {
                kind: BlockKind::Rule,
                text: String::new(),
                number: 0,
            });
            last = None;
            blank = false;
            continue;
        }

        if let Some(captures) = HEADING.captures(&trimmed) {
            let level = captures[1].len().min(3);
            let kind = match level {
                1 => BlockKind::Heading1,
                2 => BlockKind::Heading2,
                _ => BlockKind::Heading3,
            };
            blocks.push(Block {
                kind,
                text: captures[2].trim().to_owned(),
                number: 0,
            });
            last = Some(blocks.len() - 1);
            blank = false;
            continue;
        }

        if let Some(captures) = BULLET.captures(&line) {
            blocks.push(Block {
                kind: BlockKind::Bullet,
                text: captures[1].trim().to_owned(),
                number: 0,
            });
            last = Some(blocks.len() - 1);
            blank = false;
            continue;
        }

        if let Some(captures) = NUMBERED.captures(&line) {
            blocks.push(Block {
                kind: BlockKind::Numbered,
                text: captures[2].trim().to_owned(),
                number: captures[1].parse().unwrap_or(0),
            });
            last = Some(blocks.len() - 1);
            blank = false;
            continue;
        }

        if let Some(captures) = QUOTE.captures(&trimmed) {
            blocks.push(Block {
                kind: BlockKind::Quote,
                text: captures[1].trim().to_owned(),
                number: 0,
            });
            last = Some(blocks.len() - 1);
            blank = false;
            continue;
        }

        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            if TABLE_RULE.is_match(&trimmed) {
                blank = false;
                continue;
            }
            let row = trimmed
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect::<Vec<_>>()
                .join("\t");
            if let Some(index) = last
                && blocks[index].kind == BlockKind::Table
            {
                blocks[index].text.push('\n');
                blocks[index].text.push_str(&row);
            } else {
                blocks.push(Block {
                    kind: BlockKind::Table,
                    text: row,
                    number: 0,
                });
                last = Some(blocks.len() - 1);
            }
            blank = false;
            continue;
        }

        // A wrapped line belongs to the block above it; only a blank line starts a new one.
        if !blank
            && let Some(index) = last
            && matches!(
                blocks[index].kind,
                BlockKind::Paragraph | BlockKind::Bullet | BlockKind::Numbered | BlockKind::Quote
            )
        {
            blocks[index].text.push(' ');
            blocks[index].text.push_str(trimmed.trim());
            continue;
        }

        blocks.push(Block {
            kind: BlockKind::Paragraph,
            text: trimmed.trim().to_owned(),
            number: 0,
        });
        last = Some(blocks.len() - 1);
        blank = false;
    }

    if in_code {
        flush_code(&mut code, &mut blocks, &mut last);
    }
    blocks
}

/// HTML the notes carry (a centred header, links, a logo) turned into markdown text.
fn clean_html(line: &str) -> String {
    let text = HTML_LINK.replace_all(line, "[${2}](${1})");
    let text = HTML_STRONG.replace_all(&text, "**${1}**");
    let text = HTML_IMG.replace_all(&text, "");
    let text = HTML_BR.replace_all(&text, " ");
    let text = HTML_P.replace_all(&text, "");
    let text = HTML_ANY.replace_all(&text, "");
    text.trim().to_owned()
}

/// Splits one line into plain and formatted runs: bold, italics, inline code and links.
pub fn inline_runs(text: &str) -> Vec<InlineRun> {
    let bytes = text.as_bytes();
    let mut runs = Vec::new();
    let mut buffer = String::new();
    let mut index = 0usize;

    fn flush(buffer: &mut String, runs: &mut Vec<InlineRun>) {
        if buffer.is_empty() {
            return;
        }
        runs.push(InlineRun {
            kind: InlineKind::Text,
            text: std::mem::take(buffer),
        });
    }

    while index < text.len() {
        if bytes[index] == b'*'
            && index + 1 < text.len()
            && bytes[index + 1] == b'*'
            && let Some(offset) = text[index + 2..].find("**")
        {
            let end = index + 2 + offset;
            if end > index + 2 {
                flush(&mut buffer, &mut runs);
                runs.push(InlineRun {
                    kind: InlineKind::Bold,
                    text: text[index + 2..end].to_owned(),
                });
                index = end + 2;
                continue;
            }
        }

        if bytes[index] == b'`'
            && let Some(offset) = text[index + 1..].find('`')
        {
            let end = index + 1 + offset;
            if end > index + 1 {
                flush(&mut buffer, &mut runs);
                runs.push(InlineRun {
                    kind: InlineKind::Code,
                    text: text[index + 1..end].to_owned(),
                });
                index = end + 1;
                continue;
            }
        }

        if bytes[index] == b'['
            && let Some(close_offset) = text[index + 1..].find(']')
        {
            let close = index + 1 + close_offset;
            if close + 1 < text.len()
                && bytes[close + 1] == b'('
                && let Some(paren_offset) = text[close + 2..].find(')')
            {
                let paren = close + 2 + paren_offset;
                if paren > close + 1 {
                    flush(&mut buffer, &mut runs);
                    let url = text[close + 2..paren].trim().to_owned();
                    runs.push(InlineRun {
                        kind: InlineKind::Link(url),
                        text: text[index + 1..close].to_owned(),
                    });
                    index = paren + 1;
                    continue;
                }
            }
        }

        // A marker before a space, or an underscore inside a word, is plain text.
        let opens = bytes.get(index + 1).is_some_and(|next| *next != b' ')
            && (bytes[index] == b'*'
                || bytes[index] == b'_'
                    && !text[..index]
                        .chars()
                        .next_back()
                        .is_some_and(char::is_alphanumeric));
        if opens && let Some(offset) = text[index + 1..].find(bytes[index] as char) {
            let end = index + 1 + offset;
            let marker = bytes[index];
            if end > index + 1 && (end + 1 >= text.len() || bytes[end + 1] != marker) {
                flush(&mut buffer, &mut runs);
                runs.push(InlineRun {
                    kind: InlineKind::Italic,
                    text: text[index + 1..end].to_owned(),
                });
                index = end + 1;
                continue;
            }
        }

        let ch = text[index..].chars().next().unwrap_or(' ');
        buffer.push(ch);
        index += ch.len_utf8();
    }
    flush(&mut buffer, &mut runs);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(blocks: &[Block]) -> Vec<BlockKind> {
        blocks.iter().map(|block| block.kind).collect()
    }

    #[test]
    fn parses_the_release_notes_block_subset() {
        let blocks = parse(
            "# Big title\n\n## Smaller\n### Smallest\n\n- one\n- two\ncontinued\n\n1. first\n2. second\n\n> quoted\n\n---\n\n```\nlet x = 1;\n```\n\nBody line\nwrapped",
        );
        assert_eq!(
            kinds(&blocks),
            vec![
                BlockKind::Heading1,
                BlockKind::Heading2,
                BlockKind::Heading3,
                BlockKind::Bullet,
                BlockKind::Bullet,
                BlockKind::Numbered,
                BlockKind::Numbered,
                BlockKind::Quote,
                BlockKind::Rule,
                BlockKind::Code,
                BlockKind::Paragraph,
            ]
        );
        assert_eq!(blocks[0].text, "Big title");
        assert_eq!(blocks[3].text, "one");
        assert_eq!(blocks[4].text, "two continued");
        assert_eq!(blocks[5].number, 1);
        assert_eq!(blocks[6].text, "second");
        assert_eq!(blocks[7].text, "quoted");
        assert_eq!(blocks[9].text, "let x = 1;");
        assert_eq!(blocks[10].text, "Body line wrapped");
    }

    #[test]
    fn tables_skip_the_separator_and_turn_into_tab_rows() {
        let blocks = parse("| Name | Notes |\n|---|---|\n| A | **fast** |\n| B | works |");
        assert_eq!(kinds(&blocks), vec![BlockKind::Table]);
        assert_eq!(blocks[0].text, "Name\tNotes\nA\t**fast**\nB\tworks");
    }

    #[test]
    fn cleans_an_html_header_into_markdown_text() {
        let blocks = parse(
            r#"<p align="center"><a href="https://example.test"><img src="x.png" /></a> <strong>Hello</strong><br>world</p>"#,
        );
        assert_eq!(kinds(&blocks), vec![BlockKind::Paragraph]);
        assert_eq!(blocks[0].text, "[](https://example.test) **Hello** world");
        assert!(parse("   ").is_empty());
        assert!(parse("").is_empty());
    }

    #[test]
    fn inline_runs_cover_bold_italic_code_and_links() {
        let runs = inline_runs("Plain **bold** *em* `x = 1` [site](https://x.test) done");
        assert_eq!(
            runs,
            vec![
                InlineRun {
                    kind: InlineKind::Text,
                    text: "Plain ".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Bold,
                    text: "bold".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Text,
                    text: " ".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Italic,
                    text: "em".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Text,
                    text: " ".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Code,
                    text: "x = 1".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Text,
                    text: " ".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Link("https://x.test".to_owned()),
                    text: "site".to_owned()
                },
                InlineRun {
                    kind: InlineKind::Text,
                    text: " done".to_owned()
                },
            ]
        );
        // Underscores inside a word are part of it.
        assert_eq!(inline_runs("set my_port_name now").len(), 1);
        // Unpaired markers and empty markers stay literal.
        let runs = inline_runs("a * b ** c `d");
        assert_eq!(
            runs,
            vec![InlineRun {
                kind: InlineKind::Text,
                text: "a * b ** c `d".to_owned()
            }]
        );
    }
}
