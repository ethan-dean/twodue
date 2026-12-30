#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    Slashes,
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
        ("Cargo.lock" | "package-lock.json", _) | (_, "json" | "sha256") => Some(Syntax::None),
        (".gitignore" | ".dockerignore" | ".env.example" | "Dockerfile" | "Caddyfile", _)
        | (_, "toml" | "yaml" | "sh") => Some(Syntax::Hashes),
        (_, "rs" | "proto" | "mjs") => Some(Syntax::Slashes),
        (_, "sql") => Some(Syntax::Dashes),
        (_, "graphql") => Some(Syntax::Graphql),
        (_, "md") => Some(Syntax::Markup),
        _ => None,
    }
}

pub fn comment_lines_pure(source: &str, syntax: Syntax) -> Vec<u32> {
    match syntax {
        Syntax::None => Vec::new(),
        Syntax::Slashes => scan_pure(source, &["//", "/*", "#[doc", "#![doc"], false),
        Syntax::Dashes => scan_pure(source, &["--", "/*"], false),
        Syntax::Graphql => scan_pure(source, &["#", "\"\"\""], false),
        Syntax::Hashes => scan_pure(source, &["#"], true),
        Syntax::Markup => scan_pure(source, &["<!--"], false),
    }
}

fn scan_pure(source: &str, markers: &[&str], spaced: bool) -> Vec<u32> {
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
        if starts && (!spaced || separated) {
            lines.push(line);
            index += rest
                .iter()
                .position(|byte| *byte == b'\n')
                .unwrap_or(rest.len());
            continue;
        }
        let length = literal_length_pure(rest).max(1);
        line += u32::try_from(rest[..length].iter().filter(|byte| **byte == b'\n').count())
            .expect("sources are small");
        index += length;
    }
    lines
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
