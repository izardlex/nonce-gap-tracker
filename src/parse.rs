//! Field scanner for the JSONL transaction log.
//!
//! Each line is one object, e.g. `{"address":"0xabc","nonce":7}`. Only two
//! fields matter here, so a full JSON parser would be dead weight.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxRecord {
    pub address: String,
    pub nonce: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    MissingField(String),
    BadValue(String, String),
    BadNonce(String),
    Unterminated(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingField(key) => write!(f, "missing field \"{}\"", key),
            ParseError::BadValue(key, value) => write!(f, "field \"{}\" is not a string: {}", key, value),
            ParseError::BadNonce(value) => write!(f, "nonce is not a u64: {}", value),
            ParseError::Unterminated(key) => write!(f, "unterminated string for \"{}\"", key),
        }
    }
}

fn value_start<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    let at = line.find(&needle)?;
    let rest = &line[at + needle.len()..];
    let colon = rest.find(':')?;
    Some(rest[colon + 1..].trim_start())
}

pub fn string_field<'a>(line: &'a str, key: &str) -> Result<&'a str, ParseError> {
    let rest = value_start(line, key).ok_or_else(|| ParseError::MissingField(key.to_string()))?;
    let body = rest
        .strip_prefix('"')
        .ok_or_else(|| ParseError::BadValue(key.to_string(), rest.chars().take(16).collect()))?;
    let mut escaped = false;
    for (idx, ch) in body.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Ok(&body[..idx]);
        }
    }
    Err(ParseError::Unterminated(key.to_string()))
}

pub fn number_field(line: &str, key: &str) -> Result<u64, ParseError> {
    let rest = value_start(line, key).ok_or_else(|| ParseError::MissingField(key.to_string()))?;
    let raw = match rest.strip_prefix('"') {
        Some(body) => {
            let end = body
                .find('"')
                .ok_or_else(|| ParseError::Unterminated(key.to_string()))?;
            &body[..end]
        }
        None => {
            let end = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            &rest[..end]
        }
    };
    raw.parse::<u64>()
        .map_err(|_| ParseError::BadNonce(raw.to_string()))
}

pub fn parse_line(line: &str) -> Result<TxRecord, ParseError> {
    let address = string_field(line, "address")?;
    let nonce = number_field(line, "nonce")?;
    Ok(TxRecord {
        address: address.to_string(),
        nonce,
    })
}

pub fn parse_log(text: &str) -> Vec<(usize, Result<TxRecord, ParseError>)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(idx, line)| (idx + 1, parse_line(line)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_object() {
        let record = parse_line("{\"address\":\"0xabc\",\"nonce\":7}").unwrap();
        assert_eq!(record.address, "0xabc");
        assert_eq!(record.nonce, 7);
    }

    #[test]
    fn accepts_quoted_nonce() {
        let record = parse_line("{\"address\":\"0xabc\",\"nonce\":\"12\"}").unwrap();
        assert_eq!(record.nonce, 12);
    }

    #[test]
    fn rejects_text_nonce() {
        let err = parse_line("{\"address\":\"0xabc\",\"nonce\":\"abc\"}").unwrap_err();
        assert_eq!(err, ParseError::BadNonce("abc".to_string()));
    }

    #[test]
    fn skips_blank_lines_but_keeps_numbers() {
        let log = "{\"address\":\"0xa\",\"nonce\":1}\n\n{\"address\":\"0xa\",\"nonce\":2}\n";
        let parsed = parse_log(log);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].0, 3);
        assert!(parsed[1].1.is_ok());
    }

    #[test]
    fn missing_address_is_reported() {
        let err = parse_line("{\"nonce\":4}").unwrap_err();
        assert_eq!(err, ParseError::MissingField("address".to_string()));
    }
}
