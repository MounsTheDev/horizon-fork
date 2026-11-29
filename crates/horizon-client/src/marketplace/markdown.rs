//! The small Markdown reader the Marketplace's project pages need: Modrinth publishes a project's
//! description as Markdown, the registry publishes its own the same way, and both are drawn with
//! the HUD's one font. Nothing here is a full CommonMark implementation: headings, paragraphs,
//! lists, quotes, rules, fenced code and tables, with the inline formatting taken off, which is
//! what those pages actually use.

/// One piece of a description, ready to be wrapped and drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// `# text`, with its level (1 to 6).
    Heading(String, usize),
    Paragraph(String),
    /// A list item, and how deep it sits (0 for a top-level item).
    Bullet(String, usize),
    /// A numbered list item: its own marker is kept in the text (`1. …`).
    Quote(String),
    /// A fenced code block, lines kept as published.
    Code(String),
    Rule,
    /// A blank line between two blocks.
    Space,
}

/// A project's Markdown as blocks. Images are dropped (the page shows the project's gallery
/// instead), HTML tags are dropped, and a line of only markup leaves no block behind.
pub fn parse(source: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut code: Option<String> = None;
    let mut table: Vec<String> = Vec::new();
    let lines = source.replace("\r\n", "\n");
    for raw in lines.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        // Inside a fence, every line is code until the closing one.
        if let Some(code_text) = code.as_mut() {
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                out.push(Block::Code(std::mem::take(code_text)));
                code = None;
            } else {
                code_text.push_str(line);
                code_text.push('\n');
            }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            flush_table(&mut table, &mut out);
            code = Some(String::new());
            continue;
        }
        // A table row: its cells, side by side, until the table ends.
        if trimmed.starts_with('|') {
            let cells: Vec<String> = trimmed
                .trim_matches('|')
                .split('|')
                .map(|cell| inline(cell.trim()))
                .filter(|cell| !cell.is_empty() && !cell.chars().all(|c| c == '-' || c == ':'))
                .collect();
            if !cells.is_empty() {
                table.push(cells.join(" · "));
            }
            continue;
        }
        flush_table(&mut table, &mut out);
        if trimmed.is_empty() {
            if !matches!(out.last(), Some(Block::Space) | None) {
                out.push(Block::Space);
            }
            continue;
        }
        if let Some((level, text)) = heading(trimmed) {
            if !text.is_empty() {
                out.push(Block::Heading(text, level));
            }
            continue;
        }
        if is_rule(trimmed) {
            out.push(Block::Rule);
            continue;
        }
        if let Some(text) = trimmed.strip_prefix('>') {
            let text = inline(text.trim());
            if !text.is_empty() {
                out.push(Block::Quote(text));
            }
            continue;
        }
        let indent = line.len() - trimmed.len();
        let depth = (indent / 2).min(4);
        if let Some(text) = bullet(trimmed) {
            if !text.is_empty() {
                out.push(Block::Bullet(text, depth));
            }
            continue;
        }
        if let Some(text) = numbered(trimmed) {
            if !text.is_empty() {
                out.push(Block::Quote(text));
            }
            continue;
        }
        // A picture on its own line: the gallery shows it, so the text leaves it out.
        if trimmed.starts_with("![") && trimmed.ends_with(')') && !trimmed.starts_with("![![") {
            continue;
        }
        let text = inline(trimmed);
        if !text.is_empty() {
            out.push(Block::Paragraph(text));
        }
    }
    if let Some(code_text) = code {
        out.push(Block::Code(code_text));
    }
    flush_table(&mut table, &mut out);
    while matches!(out.last(), Some(Block::Space)) {
        out.pop();
    }
    out
}

fn flush_table(table: &mut Vec<String>, out: &mut Vec<Block>) {
    for row in table.drain(..) {
        out.push(Block::Bullet(row, 0));
    }
}

/// `## Title` → level 2 and `Title`.
fn heading(line: &str) -> Option<(usize, String)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = line[hashes..].trim_start();
    if !line[hashes..].starts_with(' ') && !rest.is_empty() {
        return None;
    }
    Some((hashes, inline(rest.trim_end_matches('#').trim())))
}

fn is_rule(line: &str) -> bool {
    let stripped: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    stripped.len() >= 3
        && (stripped.chars().all(|c| c == '-')
            || stripped.chars().all(|c| c == '*')
            || stripped.chars().all(|c| c == '_'))
}

/// `- text`, `* text`, `+ text` → the item's text.
fn bullet(line: &str) -> Option<String> {
    let rest = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))?;
    Some(inline(rest))
}

/// `1. text`, `12) text` → `1. text`, the marker kept in the drawn line.
fn numbered(line: &str) -> Option<String> {
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 3 {
        return None;
    }
    let rest = &line[digits..];
    let rest = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))?;
    let text = inline(rest);
    if text.is_empty() {
        return None;
    }
    Some(format!("{}. {text}", &line[..digits]))
}

/// One line with its inline Markdown taken off: links keep their label, pictures go, emphasis
/// markers and HTML tags disappear, and the usual entities become their characters.
pub fn inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '!' if chars.get(i + 1) == Some(&'[') => {
                // ![alt](url): drop the whole thing.
                i = skip_link(&chars, i + 1);
            }
            '[' => {
                let (label, next) = link_label(&chars, i);
                match next {
                    Some((url, after)) => {
                        let label = label.trim();
                        if label.is_empty() {
                            out.push_str(&url);
                        } else {
                            out.push_str(label);
                        }
                        i = after;
                    }
                    None => {
                        out.push('[');
                        i += 1;
                    }
                }
            }
            '<' => {
                // An HTML tag, or a `<https://…>` link: keep the address, drop the brackets.
                let mut j = i + 1;
                while j < chars.len() && chars[j] != '>' {
                    j += 1;
                }
                if j >= chars.len() {
                    out.push('<');
                    i += 1;
                    continue;
                }
                let inner: String = chars[i + 1..j].iter().collect();
                let address = inner.strip_prefix("http").or_else(|| inner.strip_prefix("mailto:"));
                if let Some(_rest) = address {
                    out.push_str(inner.trim());
                }
                i = j + 1;
            }
            '`' => {
                // Inline code: its backticks go, the text stays.
                i += 1;
            }
            '*' | '_' => {
                i += 1;
            }
            '&' => {
                let mut j = i + 1;
                let mut entity = String::from("&");
                while j < chars.len() && chars[j] != ';' && j - i < 10 {
                    entity.push(chars[j]);
                    j += 1;
                }
                if j < chars.len() && chars[j] == ';' {
                    entity.push(';');
                    out.push_str(match entity.as_str() {
                        "&amp;" => "&",
                        "&lt;" => "<",
                        "&gt;" => ">",
                        "&quot;" => "\"",
                        "&#39;" | "&apos;" => "'",
                        "&nbsp;" => " ",
                        _ => entity.as_str(),
                    });
                    i = j + 1;
                } else {
                    out.push('&');
                    i += 1;
                }
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The link that starts at `start` (which must be `[`): its label, then `(url)` when it has one.
fn link_label(chars: &[char], start: usize) -> (String, Option<(String, usize)>) {
    let mut depth = 0usize;
    let mut label = String::new();
    let mut i = start;
    while i < chars.len() {
        match chars[i] {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            c if depth > 0 => label.push(c),
            _ => {}
        }
        i += 1;
    }
    if i + 1 < chars.len() && chars[i + 1] == '(' {
        let mut url = String::new();
        let mut j = i + 2;
        let mut parens = 0;
        while j < chars.len() {
            match chars[j] {
                '(' => {
                    parens += 1;
                    url.push('(');
                }
                ')' => {
                    if parens == 0 {
                        return (label, Some((url, j + 1)));
                    }
                    parens -= 1;
                    url.push(')');
                }
                c => url.push(c),
            }
            j += 1;
        }
    }
    (label, None)
}

/// The index just past a `![...](...)` picture whose `[` is at `start`.
fn skip_link(chars: &[char], start: usize) -> usize {
    let (_, next) = link_label(chars, start);
    match next {
        Some((_, after)) => after,
        None => start + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_paragraphs_and_lists() {
        let blocks = parse("# Title\ntext **bold** and [a link](https://x)\n\n- one\n- two\n1. three");
        assert_eq!(blocks[0], Block::Heading("Title".into(), 1));
        assert_eq!(blocks[1], Block::Paragraph("text bold and a link".into()));
        assert_eq!(blocks[2], Block::Space);
        assert_eq!(blocks[3], Block::Bullet("one".into(), 0));
        assert_eq!(blocks[4], Block::Bullet("two".into(), 0));
        assert_eq!(blocks[5], Block::Quote("1. three".into()));
    }

    #[test]
    fn code_fences_keep_their_lines() {
        let blocks = parse("before\n```json\n{\"a\": 1}\n```\nafter");
        assert!(blocks.iter().any(|b| *b == Block::Code("{\"a\": 1}\n".into())));
    }

    #[test]
    fn pictures_go_and_tags_go() {
        let blocks = parse("![shot](https://x/y.png)\n<div align=\"center\">hi</div>");
        assert!(blocks.contains(&Block::Paragraph("hi".into())));
        assert!(!blocks.iter().any(|b| format!("{b:?}").contains("shot")));
    }
}
