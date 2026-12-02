//! Bounded, single-document YAML transport for the three native record CLIs.
use serde_json::{Map, Number, Value};
use std::{fmt, fs, io::Read, path::Path};
use yaml_rust2::{
    Yaml,
    parser::{Event, Parser},
    scanner::TScalarStyle,
};

const MAX_REQUEST_BYTES: usize = 1024 * 1024;
const REQUEST_TOO_LARGE: &str = "request exceeds 1 MiB";

const MAX_NODES: usize = 10_000;
const MAX_DEPTH: usize = 40;

pub(crate) enum ReadError {
    Io(String),
    Invalid(String),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) | Self::Invalid(message) => f.write_str(message),
        }
    }
}

pub(crate) fn read(file: &Path) -> Result<String, ReadError> {
    let path_error = |e| ReadError::Io(format!("{}: {e}", file.display()));
    if !fs::symlink_metadata(file).map_err(path_error)?.is_file() {
        return Err(ReadError::Invalid(format!(
            "not a regular file: {}",
            file.display()
        )));
    }
    let mut bytes = Vec::new();
    fs::File::open(file)
        .map_err(path_error)?
        .take(MAX_REQUEST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(path_error)?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(ReadError::Invalid(REQUEST_TOO_LARGE.into()));
    }
    String::from_utf8(bytes)
        .map_err(|_| ReadError::Invalid("batch request must be valid UTF-8".into()))
}

pub(crate) fn document(text: &str) -> Result<Value, String> {
    if text.len() > MAX_REQUEST_BYTES {
        return Err(REQUEST_TOO_LARGE.into());
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    validate_directive(text)?;
    let mut reader = Reader {
        parser: Parser::new_from_str(text).keep_tags(true),
        nodes: 0,
    };
    reader.boundary(Event::StreamStart)?;
    reader.boundary(Event::DocumentStart)?;
    let first = reader.event()?;
    let value = reader.node(first, 0)?;
    reader.boundary(Event::DocumentEnd)?;
    reader.boundary(Event::StreamEnd)?;
    Ok(value)
}

fn validate_directive(text: &str) -> Result<(), String> {
    // The event API does not expose version directives. Only the optional YAML
    // 1.2 directive may prefix a request (document boundaries are checked below).
    let mut declared = false;
    for line in text.lines().filter(|line| line.starts_with('%')) {
        if declared
            || !line.starts_with("%YAML")
            || !line.split_ascii_whitespace().eq(["%YAML", "1.2"])
        {
            return Err("only an optional %YAML 1.2 directive is supported".into());
        }
        declared = true;
    }
    Ok(())
}

struct Reader<P> {
    parser: Parser<P>,
    nodes: usize,
}

impl<P: Iterator<Item = char>> Reader<P> {
    fn boundary(&mut self, expected: Event) -> Result<(), String> {
        if self.event()? == expected {
            Ok(())
        } else {
            Err("expected one YAML document".into())
        }
    }

    fn event(&mut self) -> Result<Event, String> {
        self.parser
            .next_token()
            .map(|(event, _)| event)
            .map_err(|e| e.to_string())
    }

    fn node(&mut self, first: Event, depth: usize) -> Result<Value, String> {
        self.nodes += 1;
        if self.nodes > MAX_NODES || depth > MAX_DEPTH {
            return Err("request exceeds YAML structure limits".into());
        }
        match first {
            Event::Scalar(value, style, _, None) => scalar(value, style),
            Event::SequenceStart(_, None) => self.array(depth + 1),
            Event::MappingStart(_, None) => self.mapping(depth + 1),
            Event::Scalar(..)
            | Event::SequenceStart(..)
            | Event::MappingStart(..)
            | Event::Alias(..) => Err("YAML aliases and explicit tags are not supported".into()),
            _ => Err("expected a YAML value".into()),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, String> {
        let mut array = Vec::new();
        loop {
            let event = self.event()?;
            if event == Event::SequenceEnd {
                return Ok(Value::Array(array));
            }
            array.push(self.node(event, depth)?);
        }
    }

    fn mapping(&mut self, depth: usize) -> Result<Value, String> {
        let mut map = Map::new();
        loop {
            let event = self.event()?;
            if event == Event::MappingEnd {
                return Ok(Value::Object(map));
            }
            let key = self.key(event, depth)?;
            if map.contains_key(&key) {
                return Err(format!("duplicate YAML key: {key}"));
            }
            let event = self.event()?;
            map.insert(key, self.node(event, depth)?);
        }
    }

    fn key(&mut self, event: Event, depth: usize) -> Result<String, String> {
        let error = "YAML mapping key must be a string scalar";
        if !matches!(event, Event::Scalar(..)) {
            return Err(error.into());
        }
        match self.node(event, depth)? {
            Value::String(key) => Ok(key),
            _ => Err(error.into()),
        }
    }
}

fn scalar(value: String, style: TScalarStyle) -> Result<Value, String> {
    if style != TScalarStyle::Plain {
        return Ok(Value::String(value));
    }
    Ok(match Yaml::from_str(&value) {
        Yaml::Null => Value::Null,
        Yaml::String(value) if matches!(value.as_str(), "Null" | "NULL") => Value::Null,
        Yaml::Boolean(value) => Value::Bool(value),
        Yaml::Integer(value) => Value::Number(value.into()),
        Yaml::Real(value) => Value::Number(number(&value)?),
        Yaml::String(value) => Value::String(value),
        _ => return Err("unsupported YAML scalar".into()),
    })
}

fn number(value: &str) -> Result<Number, String> {
    let n = value
        .parse::<f64>()
        .ok()
        .and_then(Number::from_f64)
        .ok_or("invalid or non-finite YAML number")?;
    // Request integers may be spelled with a decimal or exponent (e.g. 1.0 or 1e0).
    let float = n.as_f64().ok_or("invalid YAML number")?;
    if float.fract() == 0.0 && float.abs() <= 9_007_199_254_740_991.0 {
        Ok((float as i64).into())
    } else {
        Ok(n)
    }
}
