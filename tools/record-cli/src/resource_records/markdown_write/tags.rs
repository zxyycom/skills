use yaml_rust2::{
    Yaml, YamlLoader,
    parser::{Event, Parser},
    scanner::{Marker, TScalarStyle},
};

const UNSAFE_LAYOUT: &str = "cannot edit this tags layout losslessly (use an inline list or a simple, uncommented block list)";

pub(super) fn rewrite(text: &str, tags: &[String]) -> Result<String, String> {
    let (prefix, header, suffix) = split_card(text)?;
    let value = serde_json::to_string(tags).map_err(|e| e.to_string())?;
    let replacement = match tags_field(header)? {
        Some(field) => field.replace(header, &value)?,
        None => {
            let newline = if header.ends_with("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            format!("{header}tags: {value}{newline}")
        }
    };
    Ok(format!("{prefix}{replacement}{suffix}"))
}

fn split_card(text: &str) -> Result<(&str, &str, &str), String> {
    fn delimiter(line: &str) -> bool {
        matches!(line, "---\r\n" | "---\n" | "---")
    }
    let mut lines = text.split_inclusive('\n');
    let prefix = lines
        .next()
        .filter(|line| delimiter(line))
        .ok_or("invalid frontmatter opener")?;
    let mut offset = prefix.len();
    for line in lines {
        if delimiter(line) {
            return Ok((prefix, &text[prefix.len()..offset], &text[offset..]));
        }
        offset += line.len();
    }
    Err("invalid frontmatter closer".into())
}

struct Field {
    key: Marker,
    start: Marker,
    end: Marker,
    items: Vec<(Marker, String)>,
}

impl Field {
    fn replace(&self, header: &str, value: &str) -> Result<String, String> {
        let after_colon = tags_value_start(header, self.key)?;
        let begin = byte_offset(header, self.start)?;
        let end = byte_offset(header, self.end)?;
        if self.start.line() == self.key.line() && self.end.line() == self.key.line() {
            return replace_inline(header, value, begin, end, after_colon);
        }
        if self.start.line() <= self.key.line() || self.items.is_empty() {
            return Err(UNSAFE_LAYOUT.into());
        }
        let first = line_start(header, begin);
        let remaining = block_end(header, &self.items, first, end)?;
        // Only drop the simple tag element lines. Comments around the list,
        // including one beside the top-level key, and newline bytes remain.
        Ok(format!(
            "{} {value}{}{}",
            &header[..after_colon],
            &header[after_colon..first],
            &header[remaining..]
        ))
    }
}

fn tags_value_start(header: &str, marker: Marker) -> Result<usize, String> {
    let key = byte_offset(header, marker)?;
    if marker.col() != 0 || !header[key..].starts_with("tags:") {
        return Err(UNSAFE_LAYOUT.into());
    }
    Ok(key + "tags:".len())
}

fn replace_inline(
    header: &str,
    value: &str,
    begin: usize,
    end: usize,
    after_colon: usize,
) -> Result<String, String> {
    // Only replace the brackets and their contents, not comments or whitespace.
    if begin < after_colon
        || end < begin
        || header.as_bytes().get(begin) != Some(&b'[')
        || header.as_bytes().get(end) != Some(&b']')
    {
        return Err(UNSAFE_LAYOUT.into());
    }
    Ok(format!("{}{value}{}", &header[..begin], &header[end + 1..]))
}

fn block_end(
    header: &str,
    items: &[(Marker, String)],
    first: usize,
    end: usize,
) -> Result<usize, String> {
    let mut remaining = first;
    for (marker, value) in items {
        let at = byte_offset(header, *marker)?;
        let line = line_start(header, at);
        let next = line_end(header, at);
        if line != remaining || next > end {
            return Err(UNSAFE_LAYOUT.into());
        }
        verify_block_line(&header[line..next], at - line, value)?;
        remaining = next;
    }
    if header[remaining..end]
        .lines()
        .map(str::trim)
        .any(|line| !line.is_empty() && !line.starts_with('#'))
    {
        return Err(UNSAFE_LAYOUT.into());
    }
    Ok(remaining)
}

fn verify_block_line(line: &str, scalar: usize, value: &str) -> Result<(), String> {
    if !line[..scalar].trim_start().starts_with("- ") || line.contains('#') {
        return Err(UNSAFE_LAYOUT.into());
    }
    // A scalar may span lines; each removed line must be one complete item.
    let one = YamlLoader::load_from_str(line.trim_start()).map_err(|_| UNSAFE_LAYOUT)?;
    if one != [Yaml::Array(vec![Yaml::String(value.into())])] {
        return Err(UNSAFE_LAYOUT.into());
    }
    Ok(())
}

fn next(parser: &mut Parser<impl Iterator<Item = char>>) -> Result<(Event, Marker), String> {
    parser.next_token().map_err(|e| e.to_string())
}

fn open_mapping(
    header: &str,
    parser: &mut Parser<impl Iterator<Item = char>>,
) -> Result<(), String> {
    next(parser)?; // stream start
    next(parser)?; // document start
    let (root, mark) = next(parser)?;
    if !matches!(root, Event::MappingStart(0, None))
        || header.as_bytes().get(byte_offset(header, mark)?) == Some(&b'{')
    {
        return Err(UNSAFE_LAYOUT.into());
    }
    Ok(())
}

fn tags_field(header: &str) -> Result<Option<Field>, String> {
    let mut parser = Parser::new_from_str(header).keep_tags(true);
    open_mapping(header, &mut parser)?;
    loop {
        let (event, key) = next(&mut parser)?;
        let Event::Scalar(name, ..) = event else {
            return if event == Event::MappingEnd {
                Ok(None)
            } else {
                Err(UNSAFE_LAYOUT.into())
            };
        };
        let (value, start) = next(&mut parser)?;
        if name == "tags" {
            return read_list(&mut parser, key, start, value).map(Some);
        }
        skip_value(&mut parser, value)?;
    }
}

fn read_list(
    parser: &mut Parser<impl Iterator<Item = char>>,
    key: Marker,
    start: Marker,
    value: Event,
) -> Result<Field, String> {
    if value != Event::SequenceStart(0, None) {
        return Err(UNSAFE_LAYOUT.into());
    }
    let mut items = Vec::new();
    loop {
        let (event, mark) = next(parser)?;
        match event {
            Event::Scalar(
                value,
                TScalarStyle::Plain | TScalarStyle::SingleQuoted | TScalarStyle::DoubleQuoted,
                0,
                None,
            ) => items.push((mark, value)),
            Event::SequenceEnd => {
                return Ok(Field {
                    key,
                    start,
                    end: mark,
                    items,
                });
            }
            _ => return Err(UNSAFE_LAYOUT.into()),
        }
    }
}

fn skip_value(parser: &mut Parser<impl Iterator<Item = char>>, value: Event) -> Result<(), String> {
    let mut depth = usize::from(matches!(
        value,
        Event::MappingStart(..) | Event::SequenceStart(..)
    ));
    while depth != 0 {
        match next(parser)?.0 {
            Event::MappingStart(..) | Event::SequenceStart(..) => depth += 1,
            Event::MappingEnd | Event::SequenceEnd => depth -= 1,
            Event::StreamEnd | Event::DocumentEnd => return Err(UNSAFE_LAYOUT.into()),
            _ => {}
        }
    }
    Ok(())
}

fn byte_offset(text: &str, mark: Marker) -> Result<usize, String> {
    // yaml-rust2 spans are character offsets, not UTF-8 byte coordinates.
    text.char_indices()
        .map(|(index, _)| index)
        .chain([text.len()])
        .nth(mark.index())
        .ok_or_else(|| UNSAFE_LAYOUT.into())
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |index| index + 1)
}
fn line_end(text: &str, at: usize) -> usize {
    text[at..]
        .find('\n')
        .map_or(text.len(), |index| at + index + 1)
}
