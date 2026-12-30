#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    Slashes,
    Script,
    Style,
    Dashes,
    Hashes,
    Graphql,
    Markup,
    None,
}

pub fn syntax_pure(path: &str) -> Option<Syntax> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let extension = name.rsplit('.').next().unwrap_or_default();
    match (name, extension) {
        ("Cargo.lock" | "package-lock.json", _)
        | (_, "json" | "sha256" | "png" | "pbxproj" | "swift-format") => Some(Syntax::None),
        (
            ".gitignore" | ".dockerignore" | ".prettierignore" | ".env.example" | "Dockerfile"
            | "Caddyfile",
            _,
        )
        | (_, "toml" | "yaml" | "sh") => Some(Syntax::Hashes),
        ("Local.xcconfig.example", _) | (_, "rs" | "proto" | "swift" | "xcconfig") => {
            Some(Syntax::Slashes)
        }
        (_, "js" | "mjs" | "ts" | "tsx") => Some(Syntax::Script),
        (_, "css") => Some(Syntax::Style),
        (_, "sql") => Some(Syntax::Dashes),
        (_, "graphql") => Some(Syntax::Graphql),
        (_, "md" | "html" | "plist" | "xcscheme" | "xcworkspacedata") => Some(Syntax::Markup),
        _ => None,
    }
}

pub fn comment_lines_pure(source: &str, syntax: Syntax) -> Vec<u32> {
    match syntax {
        Syntax::None => Vec::new(),
        Syntax::Slashes => scan_pure(source, &["//", "/*", "#[doc", "#![doc"], syntax),
        Syntax::Script => scan_pure(source, &["//", "/*"], syntax),
        Syntax::Style => scan_pure(source, &["/*"], syntax),
        Syntax::Dashes => scan_pure(source, &["--", "/*"], syntax),
        Syntax::Graphql => scan_pure(source, &["#", "\"\"\""], syntax),
        Syntax::Hashes => scan_pure(source, &["#"], syntax),
        Syntax::Markup => scan_pure(source, &["<!--"], syntax),
    }
}

fn scan_pure(source: &str, markers: &[&str], syntax: Syntax) -> Vec<u32> {
    let bytes = source.as_bytes();
    let mut lines = Vec::new();
    let mut line: u32 = 1;
    let mut index = 0;
    if source.starts_with("#!/") {
        index = source.find('\n').unwrap_or(source.len());
    }
    while index < bytes.len() {
        let rest = &source.as_bytes()[index..];
        let starts = markers
            .iter()
            .any(|marker| rest.starts_with(marker.as_bytes()));
        let separated = index == 0 || bytes[index - 1].is_ascii_whitespace();
        if starts && (syntax != Syntax::Hashes || separated) {
            lines.push(line);
            index += rest
                .iter()
                .position(|byte| *byte == b'\n')
                .unwrap_or(rest.len());
            continue;
        }
        let quoted = syntax == Syntax::Script && (index == 0 || !in_word_pure(bytes[index - 1]));
        let length = if quoted && rest[0] == b'\'' {
            line_quoted_length_pure(rest)
        } else {
            literal_length_pure(rest).max(1)
        };
        line += u32::try_from(rest[..length].iter().filter(|byte| **byte == b'\n').count())
            .expect("sources are small");
        index += length;
    }
    lines
}

const fn in_word_pure(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
}

fn line_quoted_length_pure(rest: &[u8]) -> usize {
    let length = quoted_length_pure(rest, b'\'').min(rest.len());
    if rest[..length].contains(&b'\n') {
        1
    } else {
        length
    }
}

fn literal_length_pure(rest: &[u8]) -> usize {
    match rest {
        [b'"', ..] => quoted_length_pure(rest, b'"'),
        [b'`', ..] => quoted_length_pure(rest, b'`'),
        [b'r', b'"', ..] => closing_pure(rest, 2, b"\""),
        [b'r', b'#', b'"', ..] => closing_pure(rest, 3, b"\"#"),
        [b'\'', b'\\', _, b'\'', ..] => 4,
        [b'\'', _, b'\'', ..] => 3,
        _ => 1,
    }
}

fn closing_pure(rest: &[u8], start: usize, terminator: &[u8]) -> usize {
    assert!(!terminator.is_empty());
    rest[start..]
        .windows(terminator.len())
        .position(|window| window == terminator)
        .map_or(rest.len(), |position| start + position + terminator.len())
}

fn quoted_length_pure(rest: &[u8], quote: u8) -> usize {
    assert!(rest[0] == quote);
    let mut index = 1;
    while index < rest.len() {
        match rest[index] {
            b'\\' => index += 2,
            byte if byte == quote => return index + 1,
            _ => index += 1,
        }
    }
    rest.len()
}
