//! Reads .txt, .srt and .md files and turns them into styled text.

use std::path::Path;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// How a piece of script text should look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Size relative to normal script text.
    pub scale: f32,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            scale: 1.0,
            bold: false,
            italic: false,
            strike: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: Style,
}

/// A script, ready to be laid out on screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    pub spans: Vec<Span>,
}

pub const EXTENSIONS: [&str; 4] = ["txt", "srt", "md", "markdown"];

impl Script {
    pub fn load(path: &Path) -> Result<Self, String> {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !EXTENSIONS.contains(&ext.as_str()) {
            return Err("Only .txt, .srt and .md files can be opened".to_owned());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("Could not read the file: {e}"))?;
        let text = decode(&bytes);
        let script = match ext.as_str() {
            "srt" => parse_srt(&text),
            "md" | "markdown" => parse_markdown(&text),
            _ => parse_txt(&text),
        };
        if script.plain_text().trim().is_empty() {
            return Err("This file has no text in it".to_owned());
        }
        Ok(script)
    }

    fn plain(text: String) -> Self {
        Self {
            spans: vec![Span {
                text,
                style: Style::default(),
            }],
        }
    }

    pub fn plain_text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

/// Decode as UTF-8 or UTF-16, or guess an older encoding such as Big5 or GBK.
fn decode(bytes: &[u8]) -> String {
    let text = if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(bytes) {
        encoding.decode(bytes).0.into_owned()
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        text.to_owned()
    } else {
        let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Allow);
        detector.feed(bytes, true);
        let encoding = detector.guess(None, chardetng::Utf8Detection::Deny);
        encoding.decode(bytes).0.into_owned()
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn parse_txt(text: &str) -> Script {
    Script::plain(text.replace('\t', "    ").trim_end().to_owned())
}

pub fn parse_srt(text: &str) -> Script {
    let mut lines: Vec<String> = Vec::new();
    let mut found_timing = false;

    for raw in text.lines() {
        let line = raw.trim();
        if is_srt_timing(line) {
            // The line right before a timestamp is the cue number.
            if lines.last().is_some_and(|l| is_number(l)) {
                lines.pop();
            }
            found_timing = true;
        } else if !line.is_empty() {
            let line = strip_srt_tags(line);
            if !line.is_empty() {
                lines.push(line);
            }
        }
    }

    if found_timing {
        Script::plain(lines.join("\n"))
    } else {
        parse_txt(text) // Not really subtitles: show it as it is.
    }
}

fn is_number(line: &str) -> bool {
    !line.is_empty() && line.chars().all(|c| c.is_ascii_digit())
}

fn is_srt_timing(line: &str) -> bool {
    let is_time = |s: &str| {
        s.contains(':')
            && s.chars()
                .all(|c| c.is_ascii_digit() || matches!(c, ':' | ',' | '.'))
    };
    line.split_once("-->").is_some_and(|(start, end)| {
        // Positions such as `X1:40` may follow the end time.
        is_time(start.trim()) && end.split_whitespace().next().is_some_and(is_time)
    })
}

/// Remove `<i>`-style tags and `{\an8}`-style position codes, and nothing else.
fn strip_srt_tags(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find(['<', '{']) {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let close = if tail.starts_with('<') { '>' } else { '}' };
        match tail.find(close) {
            Some(end) if is_srt_tag(&tail[1..end], close) => rest = &tail[end + 1..],
            _ => {
                out.push_str(&tail[..1]);
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out.trim().to_owned()
}

fn is_srt_tag(inner: &str, close: char) -> bool {
    if close == '}' {
        return inner.starts_with('\\');
    }
    let name = inner
        .trim_start_matches('/')
        .split(|c: char| c.is_whitespace())
        .next()
        .unwrap_or_default()
        .to_lowercase();
    matches!(name.as_str(), "i" | "b" | "u" | "s" | "font")
}

pub fn parse_markdown(text: &str) -> Script {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut md = Markdown::default();
    for event in Parser::new_ext(text, options) {
        md.event(event);
    }
    md.finish()
}

#[derive(Default)]
struct Markdown {
    spans: Vec<Span>,
    heading: Option<f32>,
    bold: usize,
    italic: usize,
    strike: usize,
    /// One entry per nested list, with the next number if it is numbered.
    lists: Vec<Option<u64>>,
    first_cell: bool,
    in_metadata: bool,
    /// Newlines owed before the next text.
    breaks: usize,
}

impl Markdown {
    fn push(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let breaks = std::mem::take(&mut self.breaks);
        if breaks > 0 && !self.spans.is_empty() {
            self.add_span(&"\n".repeat(breaks), Style::default());
        }
        let style = Style {
            scale: self.heading.unwrap_or(1.0),
            bold: self.bold > 0 || self.heading.is_some(),
            italic: self.italic > 0,
            strike: self.strike > 0,
        };
        self.add_span(text, style);
    }

    fn add_span(&mut self, text: &str, style: Style) {
        match self.spans.last_mut() {
            Some(last) if last.style == style => last.text.push_str(text),
            _ => self.spans.push(Span {
                text: text.to_owned(),
                style,
            }),
        }
    }

    /// Make sure the next text starts after at least `count` newlines.
    fn line_break(&mut self, count: usize) {
        self.breaks = self.breaks.max(count);
    }

    /// Blank line between blocks, but keep lists tight.
    fn block_break(&mut self) {
        self.line_break(if self.lists.is_empty() { 2 } else { 1 });
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) if !self.in_metadata => self.push(&text.replace('\t', "    ")),
            Event::Code(text) => self.push(&text),
            Event::SoftBreak => self.push(" "),
            Event::HardBreak => self.breaks += 1,
            Event::InlineHtml(html) if html.to_lowercase().starts_with("<br") => self.breaks += 1,
            Event::Rule => {
                self.block_break();
                self.push("———");
                self.block_break();
            }
            Event::TaskListMarker(done) => self.push(if done { "[x] " } else { "[ ] " }),
            _ => {} // Other HTML, including comments, is not meant to be read aloud.
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.block_break();
                self.heading = Some(match level {
                    HeadingLevel::H1 => 1.4,
                    HeadingLevel::H2 => 1.25,
                    _ => 1.1,
                });
            }
            Tag::List(first) => {
                self.block_break();
                self.lists.push(first);
            }
            Tag::Item => {
                self.line_break(1);
                let indent = "    ".repeat(self.lists.len().saturating_sub(1));
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}. ", *number - 1)
                    }
                    _ => "• ".to_owned(),
                };
                self.push(&format!("{indent}{marker}"));
            }
            Tag::TableHead | Tag::TableRow => {
                self.line_break(1);
                self.first_cell = true;
            }
            Tag::TableCell => {
                if !std::mem::take(&mut self.first_cell) {
                    self.push("  |  ");
                }
            }
            Tag::Strong => self.bold += 1,
            Tag::Emphasis => self.italic += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::MetadataBlock(_) => self.in_metadata = true,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_) => {
                self.heading = None;
                self.block_break();
            }
            TagEnd::List(_) => {
                self.lists.pop();
                self.block_break();
            }
            TagEnd::Paragraph | TagEnd::CodeBlock | TagEnd::Table => self.block_break(),
            TagEnd::Strong => self.bold -= 1,
            TagEnd::Emphasis => self.italic -= 1,
            TagEnd::Strikethrough => self.strike -= 1,
            TagEnd::MetadataBlock(_) => self.in_metadata = false,
            _ => {}
        }
    }

    fn finish(mut self) -> Script {
        if let Some(last) = self.spans.last_mut() {
            last.text.truncate(last.text.trim_end().len());
        }
        Script { spans: self.spans }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_keeps_lines_and_blank_lines() {
        assert_eq!(parse_txt("One\n\nTwo\n\n").plain_text(), "One\n\nTwo");
    }

    #[test]
    fn srt_keeps_only_spoken_text() {
        let srt = "1\n00:00:01,000 --> 00:00:03,500\n<i>Hello</i> there\nsecond line\n\n\
                   2\n00:00:04,000 --> 00:00:06,000 X1:40 X2:600\n{\\an8}<font color=\"#fff\">Bye</font>\n";
        assert_eq!(parse_srt(srt).plain_text(), "Hello there\nsecond line\nBye");
    }

    #[test]
    fn srt_keeps_spoken_numbers_and_symbols() {
        let srt = "1\n00:00:01,000 --> 00:00:02,000\n2024\n\n2\n00:00:03,000 --> 00:00:04,000\n3 < 5 {ok} 你好 <3\n";
        assert_eq!(parse_srt(srt).plain_text(), "2024\n3 < 5 {ok} 你好 <3");
    }

    #[test]
    fn srt_without_timestamps_is_shown_as_text() {
        assert_eq!(parse_srt("just\n\ntext").plain_text(), "just\n\ntext");
    }

    #[test]
    fn markdown_hides_symbols_and_spaces_blocks() {
        let md = "# Title\n\nHello **big** world\nsame line\n\n- one\n- two\n  - nested\n\n3. three\n4. four\n\nEnd";
        assert_eq!(
            parse_markdown(md).plain_text(),
            "Title\n\nHello big world same line\n\n• one\n• two\n    • nested\n\n3. three\n4. four\n\nEnd"
        );
    }

    #[test]
    fn markdown_styles() {
        let script = parse_markdown("# Title\n\nHello **big** *soft*");
        let find = |t: &str| script.spans.iter().find(|s| s.text == t).unwrap().style;
        assert!(find("Title").scale > 1.0);
        assert!(find("big").bold);
        assert!(find("soft").italic);
    }

    #[test]
    fn markdown_skips_front_matter_and_comments() {
        let md = "---\ntitle: x\n---\n\nHi<br>there\n\n<!-- note -->\n\nBye";
        assert_eq!(parse_markdown(md).plain_text(), "Hi\nthere\n\nBye");
    }

    #[test]
    fn markdown_tables_are_one_row_per_line() {
        let md = "| a | b |\n|---|---|\n| c | d |";
        assert_eq!(parse_markdown(md).plain_text(), "a  |  b\nc  |  d");
    }

    #[test]
    fn decodes_common_encodings() {
        assert_eq!(decode("\u{feff}A\r\nB".as_bytes()), "A\nB");
        assert_eq!(decode(&[0xff, 0xfe, 0x60, 0x4f, 0x7d, 0x59]), "你好");
        let text = "各位觀眾晚安,歡迎收看今天的節目。我們將會介紹最新的消息。";
        let (big5, ..) = encoding_rs::BIG5.encode(text);
        assert_eq!(decode(&big5), text);
    }

    #[test]
    fn rejects_other_files() {
        assert!(Script::load(Path::new("video.mp4")).is_err());
    }
}
