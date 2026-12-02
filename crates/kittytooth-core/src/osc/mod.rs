//! OSC output: presets, encoding, rate-limited per-target senders, chatbox and OSCQuery.

pub mod chatbox;
pub mod oscquery;
pub mod presets;
pub mod sender;
pub mod triggers;

use serde::Serialize;

use crate::error::{KtError, KtResult};

/// Prefix VRChat uses for avatar parameters.
pub const AVATAR_PREFIX: &str = "/avatar/parameters/";

/// A typed OSC argument.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum OscValue {
    Int(i32),
    Float(f32),
    Bool(bool),
}

impl OscValue {
    pub fn to_rosc(self) -> rosc::OscType {
        match self {
            OscValue::Int(i) => rosc::OscType::Int(i),
            OscValue::Float(f) => rosc::OscType::Float(f),
            OscValue::Bool(b) => rosc::OscType::Bool(b),
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            OscValue::Int(_) => "int",
            OscValue::Float(_) => "float",
            OscValue::Bool(_) => "bool",
        }
    }

    pub fn display(self) -> String {
        match self {
            OscValue::Int(i) => i.to_string(),
            OscValue::Float(f) => format!("{f:.3}"),
            OscValue::Bool(b) => b.to_string(),
        }
    }
}

/// Encodes a single OSC message.
pub fn encode_message(address: &str, args: Vec<rosc::OscType>) -> KtResult<Vec<u8>> {
    rosc::encoder::encode(&rosc::OscPacket::Message(rosc::OscMessage {
        addr: address.to_string(),
        args,
    }))
    .map_err(|e| KtError::InvalidOscAddress(format!("{address}: {e}")))
}

/// Normalises a user-entered address: bare names get the avatar parameter prefix.
pub fn normalize_address(input: &str) -> KtResult<String> {
    let s = input.trim();
    if s.is_empty() {
        return Err(KtError::InvalidOscAddress(input.to_string()));
    }
    let full = if s.starts_with('/') {
        s.to_string()
    } else {
        format!("{AVATAR_PREFIX}{s}")
    };
    let bad = |c: char| c.is_whitespace() || c.is_control() || "#*,?[]{}".contains(c);
    if full.len() > 256 || full.ends_with('/') || full.contains("//") || full.chars().any(bad) {
        return Err(KtError::InvalidOscAddress(input.to_string()));
    }
    Ok(full)
}

/// A custom OSC target address: either an exact OSC path or a glob/regex pattern matched
/// against the active VRChat avatar's parameters.
#[derive(Debug, Clone)]
pub enum AddressPattern {
    Exact(String),
    Pattern {
        regex: regex::Regex,
        full_path: bool,
    },
}

impl AddressPattern {
    /// Returns true if `avatar_addr` (e.g. `/avatar/parameters/MyHeartBeat`) matches this pattern.
    pub fn matches(&self, avatar_addr: &str) -> bool {
        match self {
            AddressPattern::Exact(a) => a == avatar_addr,
            AddressPattern::Pattern { regex, full_path } => {
                if *full_path {
                    regex.is_match(avatar_addr)
                } else {
                    avatar_addr
                        .strip_prefix(AVATAR_PREFIX)
                        .is_some_and(|name| regex.is_match(name))
                }
            }
        }
    }
}

fn has_regex_syntax(s: &str) -> bool {
    s.contains(".*")
        || s.contains(".+")
        || s.contains(".?")
        || s.chars()
            .any(|c| matches!(c, '\\' | '(' | ')' | '|' | '^' | '$' | '{' | '}' | '[' | ']'))
}

fn glob_to_regex(glob: &str) -> String {
    let mut out = String::with_capacity(glob.len() * 2);
    for c in glob.chars() {
        match c {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            _ => out.push_str(&regex::escape(&c.to_string())),
        }
    }
    out
}

/// Parses a custom OSC mapping address as either an exact address or a glob/regex pattern.
pub fn parse_address_pattern(input: &str) -> KtResult<AddressPattern> {
    let s = input.trim();
    if s.is_empty() || s.len() > 256 || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(KtError::InvalidOscAddress(input.to_string()));
    }
    if let Some(rest) = s.strip_prefix("regex:") {
        let pat = rest.trim();
        if pat.is_empty() {
            return Err(KtError::InvalidOscAddress(input.to_string()));
        }
        let full_path = pat.starts_with('/') || pat.starts_with("^/");
        let regex = regex::Regex::new(pat)
            .map_err(|_| KtError::InvalidOscAddress(input.to_string()))?;
        return Ok(AddressPattern::Pattern { regex, full_path });
    }
    let is_pattern = s.chars().any(|c| {
        matches!(
            c,
            '*' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '+' | '^' | '$' | '\\'
        )
    });
    if !is_pattern {
        return normalize_address(s).map(AddressPattern::Exact);
    }
    let full_path = s.starts_with('/') || s.starts_with("^/");
    let pat = if has_regex_syntax(s) {
        s.to_string()
    } else {
        glob_to_regex(s)
    };
    let regex =
        regex::Regex::new(&pat).map_err(|_| KtError::InvalidOscAddress(input.to_string()))?;
    Ok(AddressPattern::Pattern { regex, full_path })
}

/// Validates a custom OSC mapping address (exact address or glob/regex pattern).
pub fn validate_custom_address(input: &str) -> KtResult<()> {
    parse_address_pattern(input).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_normalization() {
        assert_eq!(normalize_address("HR").unwrap(), "/avatar/parameters/HR");
        assert_eq!(
            normalize_address(" Foo/Bar ").unwrap(),
            "/avatar/parameters/Foo/Bar"
        );
        assert_eq!(normalize_address("/custom/addr").unwrap(), "/custom/addr");
        for bad in [
            "",
            "  ",
            "has space",
            "/a//b",
            "/a/",
            "a#b",
            "x*",
            "a,b",
            "q?",
            "[x]",
            "{y}",
        ] {
            assert!(normalize_address(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn encodes_messages() {
        let b = encode_message("/avatar/parameters/HR", vec![OscValue::Int(72).to_rosc()]).unwrap();
        let (_, pkt) = rosc::decoder::decode_udp(&b).unwrap();
        match pkt {
            rosc::OscPacket::Message(m) => {
                assert_eq!(m.addr, "/avatar/parameters/HR");
                assert_eq!(m.args, vec![rosc::OscType::Int(72)]);
            }
            _ => panic!(),
        }
    }

    #[test]
    fn value_display() {
        assert_eq!(OscValue::Float(0.5).display(), "0.500");
        assert_eq!(OscValue::Int(3).kind(), "int");
        assert_eq!(OscValue::Bool(true).display(), "true");
    }
}
