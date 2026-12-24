const MAX_DEPTH: usize = 128;
const SNIPPET_WINDOW_RADIUS: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonMode {
    Format,
    Minify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonIndent {
    TwoSpaces,
    FourSpaces,
    Tab,
}

impl JsonIndent {
    pub fn as_str(&self) -> &'static str {
        match self {
            JsonIndent::TwoSpaces => "  ",
            JsonIndent::FourSpaces => "    ",
            JsonIndent::Tab => "\t",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            JsonIndent::TwoSpaces => "2 Spaces",
            JsonIndent::FourSpaces => "4 Spaces",
            JsonIndent::Tab => "Tab",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonOptions {
    pub indent: JsonIndent,
    pub sort_keys: bool,
}

impl Default for JsonOptions {
    fn default() -> Self {
        Self {
            indent: JsonIndent::TwoSpaces,
            sort_keys: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    pub message: String,
    pub line: usize,
    pub column: usize,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonResult {
    Empty,
    Formatted { text: String, line_count: usize },
    Error(JsonError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

pub fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.bytes().filter(|&b| b == b'\n').count() + 1
    }
}

pub fn process_json(input: &str, mode: JsonMode, options: JsonOptions) -> JsonResult {
    if input.trim().is_empty() {
        return JsonResult::Empty;
    }

    let mut parser = Parser::new(input);
    let mut value = match parser.parse() {
        Ok(v) => v,
        Err(err) => return JsonResult::Error(err),
    };

    if options.sort_keys {
        sort_value_keys(&mut value);
    }

    let mut out = String::with_capacity(input.len());
    match mode {
        JsonMode::Format => write_pretty(&value, options.indent.as_str(), 0, &mut out),
        JsonMode::Minify => write_minified(&value, &mut out),
    }

    let line_count = count_lines(&out);
    JsonResult::Formatted {
        text: out,
        line_count,
    }
}

fn sort_value_keys(value: &mut JsonValue) {
    match value {
        JsonValue::Array(items) => {
            for item in items {
                sort_value_keys(item);
            }
        }
        JsonValue::Object(entries) => {
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (_, v) in entries {
                sort_value_keys(v);
            }
        }
        _ => {}
    }
}

fn write_escaped_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0C' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_indent(out: &mut String, indent: &str, depth: usize) {
    for _ in 0..depth {
        out.push_str(indent);
    }
}

fn write_pretty(value: &JsonValue, indent: &str, depth: usize, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(true) => out.push_str("true"),
        JsonValue::Bool(false) => out.push_str("false"),
        JsonValue::Number(raw) => out.push_str(raw),
        JsonValue::String(s) => write_escaped_string(s, out),
        JsonValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                write_indent(out, indent, depth + 1);
                write_pretty(item, indent, depth + 1, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            write_indent(out, indent, depth);
            out.push(']');
        }
        JsonValue::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (key, val)) in entries.iter().enumerate() {
                write_indent(out, indent, depth + 1);
                write_escaped_string(key, out);
                out.push_str(": ");
                write_pretty(val, indent, depth + 1, out);
                if i + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            write_indent(out, indent, depth);
            out.push('}');
        }
    }
}

fn write_minified(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(true) => out.push_str("true"),
        JsonValue::Bool(false) => out.push_str("false"),
        JsonValue::Number(raw) => out.push_str(raw),
        JsonValue::String(s) => write_escaped_string(s, out),
        JsonValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_minified(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(entries) => {
            out.push('{');
            for (i, (key, val)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_escaped_string(key, out);
                out.push(':');
                write_minified(val, out);
            }
            out.push('}');
        }
    }
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    column: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
            line: 1,
            column: 1,
        }
    }

    fn parse(&mut self) -> Result<JsonValue, JsonError> {
        self.skip_whitespace();
        let value = self.parse_value(0)?;
        self.skip_whitespace();
        if let Some(ch) = self.peek_char() {
            return Err(self.error_here(format!("Unexpected trailing character '{}'", ch)));
        }
        Ok(value)
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek_byte() {
            match b {
                b' ' | b'\t' | b'\r' => {
                    self.pos += 1;
                    self.column += 1;
                }
                b'\n' => {
                    self.pos += 1;
                    self.line += 1;
                    self.column = 1;
                }
                _ => break,
            }
        }
    }

    fn error_at(&self, message: impl Into<String>, line: usize, column: usize) -> JsonError {
        let snippet = build_error_snippet(self.input, line, column);
        JsonError {
            message: message.into(),
            line,
            column,
            snippet,
        }
    }

    fn error_here(&self, message: impl Into<String>) -> JsonError {
        self.error_at(message, self.line, self.column)
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        self.skip_whitespace();
        match self.peek_byte() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal("false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal("null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(_) => {
                let ch = self.peek_char().unwrap_or('?');
                Err(self.error_here(format!("Unexpected character '{}'", ch)))
            }
            None => Err(self.error_here("Unexpected end of JSON input")),
        }
    }

    fn parse_literal(&mut self, expected: &str, value: JsonValue) -> Result<JsonValue, JsonError> {
        let start_line = self.line;
        let start_col = self.column;
        for exp_ch in expected.chars() {
            match self.peek_char() {
                Some(ch) if ch == exp_ch => {
                    self.next_char();
                }
                _ => {
                    return Err(self.error_at(
                        format!("Invalid token, expected '{}'", expected),
                        start_line,
                        start_col,
                    ));
                }
            }
        }
        Ok(value)
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        if depth > MAX_DEPTH {
            return Err(self.error_here("JSON nesting depth exceeds maximum limit"));
        }
        self.next_char();
        self.skip_whitespace();

        let mut items = Vec::new();
        if self.peek_byte() == Some(b']') {
            self.next_char();
            return Ok(JsonValue::Array(items));
        }

        loop {
            let item = self.parse_value(depth)?;
            items.push(item);
            self.skip_whitespace();

            match self.peek_byte() {
                Some(b',') => {
                    let comma_line = self.line;
                    let comma_col = self.column;
                    self.next_char();
                    self.skip_whitespace();
                    if self.peek_byte() == Some(b']') {
                        return Err(self.error_at(
                            "Trailing comma is not allowed in JSON arrays",
                            comma_line,
                            comma_col,
                        ));
                    }
                }
                Some(b']') => {
                    self.next_char();
                    return Ok(JsonValue::Array(items));
                }
                Some(_) => {
                    let ch = self.peek_char().unwrap_or('?');
                    return Err(
                        self.error_here(format!("Expected ',' or ']' in array, found '{}'", ch))
                    );
                }
                None => {
                    return Err(self.error_here("Unterminated array, expected ']'"));
                }
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        if depth > MAX_DEPTH {
            return Err(self.error_here("JSON nesting depth exceeds maximum limit"));
        }
        self.next_char();
        self.skip_whitespace();

        let mut entries = Vec::new();
        if self.peek_byte() == Some(b'}') {
            self.next_char();
            return Ok(JsonValue::Object(entries));
        }

        loop {
            self.skip_whitespace();
            if self.peek_byte() != Some(b'"') {
                return match self.peek_char() {
                    Some(ch) => Err(self.error_here(format!(
                        "Expected double-quoted property name, found '{}'",
                        ch
                    ))),
                    None => Err(self.error_here("Unterminated object, expected property name")),
                };
            }
            let key = self.parse_string()?;
            self.skip_whitespace();

            match self.peek_byte() {
                Some(b':') => {
                    self.next_char();
                }
                Some(_) => {
                    let ch = self.peek_char().unwrap_or('?');
                    return Err(
                        self.error_here(format!("Expected ':' after property name, found '{}'", ch))
                    );
                }
                None => {
                    return Err(self.error_here("Expected ':' after property name"));
                }
            }

            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_whitespace();

            match self.peek_byte() {
                Some(b',') => {
                    let comma_line = self.line;
                    let comma_col = self.column;
                    self.next_char();
                    self.skip_whitespace();
                    if self.peek_byte() == Some(b'}') {
                        return Err(self.error_at(
                            "Trailing comma is not allowed in JSON objects",
                            comma_line,
                            comma_col,
                        ));
                    }
                }
                Some(b'}') => {
                    self.next_char();
                    return Ok(JsonValue::Object(entries));
                }
                Some(_) => {
                    let ch = self.peek_char().unwrap_or('?');
                    return Err(
                        self.error_here(format!("Expected ',' or '}}' in object, found '{}'", ch))
                    );
                }
                None => {
                    return Err(self.error_here("Unterminated object, expected '}'"));
                }
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        let open_line = self.line;
        let open_col = self.column;
        self.next_char();

        let mut out = String::new();
        while let Some(ch) = self.peek_char() {
            match ch {
                '"' => {
                    self.next_char();
                    return Ok(out);
                }
                '\\' => {
                    self.next_char();
                    let esc_line = self.line;
                    let esc_col = self.column;
                    let esc = match self.next_char() {
                        Some(c) => c,
                        None => {
                            return Err(self.error_at(
                                "Unterminated escape sequence in string",
                                esc_line,
                                esc_col,
                            ));
                        }
                    };
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\x08'),
                        'f' => out.push('\x0C'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.peek_byte() != Some(b'\\') {
                                    return Err(self.error_at(
                                        "Lone high UTF-16 surrogate in string",
                                        esc_line,
                                        esc_col,
                                    ));
                                }
                                self.next_char();
                                if self.next_char() != Some('u') {
                                    return Err(self.error_at(
                                        "Expected \\u low surrogate after high surrogate",
                                        esc_line,
                                        esc_col,
                                    ));
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.error_at(
                                        "Invalid low UTF-16 surrogate in string",
                                        esc_line,
                                        esc_col,
                                    ));
                                }
                                let combined = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                match char::from_u32(combined) {
                                    Some(c) => out.push(c),
                                    None => {
                                        return Err(self.error_at(
                                            "Invalid Unicode scalar value",
                                            esc_line,
                                            esc_col,
                                        ));
                                    }
                                }
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(self.error_at(
                                    "Lone low UTF-16 surrogate in string",
                                    esc_line,
                                    esc_col,
                                ));
                            } else {
                                match char::from_u32(code as u32) {
                                    Some(c) => out.push(c),
                                    None => {
                                        return Err(self.error_at(
                                            "Invalid Unicode escape sequence",
                                            esc_line,
                                            esc_col,
                                        ));
                                    }
                                }
                            }
                        }
                        other => {
                            return Err(self.error_at(
                                format!("Invalid escape character '\\{}'", other),
                                esc_line,
                                esc_col,
                            ));
                        }
                    }
                }
                c if (c as u32) < 0x20 => {
                    return Err(self.error_here(format!(
                        "Unescaped control character (0x{:02X}) in string",
                        c as u32
                    )));
                }
                c => {
                    self.next_char();
                    out.push(c);
                }
            }
        }

        Err(self.error_at("Unterminated string literal", open_line, open_col))
    }

    fn parse_hex4(&mut self) -> Result<u16, JsonError> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let line = self.line;
            let col = self.column;
            let ch = match self.next_char() {
                Some(c) => c,
                None => {
                    return Err(self.error_at(
                        "Incomplete Unicode escape sequence (expected 4 hex digits)",
                        line,
                        col,
                    ));
                }
            };
            let digit = match ch.to_digit(16) {
                Some(d) => d as u16,
                None => {
                    return Err(self.error_at(
                        format!("Invalid hex digit '{}' in Unicode escape", ch),
                        line,
                        col,
                    ));
                }
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<JsonValue, JsonError> {
        let start = self.pos;

        if self.peek_byte() == Some(b'-') {
            self.next_char();
        }

        match self.peek_byte() {
            Some(b'0') => {
                self.next_char();
                if matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                    return Err(self.error_here("Leading zeros are not allowed in JSON numbers"));
                }
            }
            Some(b'1'..=b'9') => {
                self.next_char();
                while matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                    self.next_char();
                }
            }
            _ => {
                return Err(self.error_here("Invalid number: expected digit"));
            }
        }

        if self.peek_byte() == Some(b'.') {
            self.next_char();
            if !matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                return Err(self.error_here("Invalid number: expected digit after decimal point"));
            }
            while matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                self.next_char();
            }
        }

        if matches!(self.peek_byte(), Some(b'e' | b'E')) {
            self.next_char();
            if matches!(self.peek_byte(), Some(b'+' | b'-')) {
                self.next_char();
            }
            if !matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                return Err(self.error_here("Invalid number: expected digit in exponent"));
            }
            while matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                self.next_char();
            }
        }

        Ok(JsonValue::Number(self.input[start..self.pos].to_string()))
    }
}

fn build_error_snippet(input: &str, line: usize, column: usize) -> String {
    let target_line = input.lines().nth(line.saturating_sub(1)).unwrap_or("");
    let cleaned = target_line.trim_end_matches('\r');
    let chars: Vec<char> = cleaned.chars().collect();
    let col_idx = column.saturating_sub(1).min(chars.len());
    let start = col_idx.saturating_sub(SNIPPET_WINDOW_RADIUS);
    let end = (col_idx + SNIPPET_WINDOW_RADIUS).min(chars.len());
    let prefix_dots = if start > 0 { "..." } else { "" };
    let suffix_dots = if end < chars.len() { "..." } else { "" };
    let window: String = chars[start..end].iter().collect();
    let line_prefix = format!("{:>4} | ", line);
    let caret_offset = prefix_dots.len() + (col_idx - start);
    let caret_pad = " ".repeat(caret_offset);
    format!(
        "{}{}{}{}\n     | {}^",
        line_prefix, prefix_dots, window, suffix_dots, caret_pad
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_pretty_two_spaces_preserving_key_order() {
        let input = r#"{"z":1,"a":[true,false,null,{"k":"v"}]}"#;
        let result = process_json(input, JsonMode::Format, JsonOptions::default());
        let expected = "{\n  \"z\": 1,\n  \"a\": [\n    true,\n    false,\n    null,\n    {\n      \"k\": \"v\"\n    }\n  ]\n}";
        assert_eq!(
            result,
            JsonResult::Formatted {
                text: expected.to_string(),
                line_count: 11,
            }
        );
    }

    #[test]
    fn formats_with_four_spaces_and_tab() {
        let input = r#"{"a":[1]}"#;
        let four = process_json(
            input,
            JsonMode::Format,
            JsonOptions {
                indent: JsonIndent::FourSpaces,
                sort_keys: false,
            },
        );
        assert_eq!(
            four,
            JsonResult::Formatted {
                text: "{\n    \"a\": [\n        1\n    ]\n}".to_string(),
                line_count: 5,
            }
        );

        let tab = process_json(
            input,
            JsonMode::Format,
            JsonOptions {
                indent: JsonIndent::Tab,
                sort_keys: false,
            },
        );
        assert_eq!(
            tab,
            JsonResult::Formatted {
                text: "{\n\t\"a\": [\n\t\t1\n\t]\n}".to_string(),
                line_count: 5,
            }
        );
    }

    #[test]
    fn minifies_json_and_preserves_large_numbers() {
        let input = "{\n  \"big\": 900719925474099312345,\n  \"dec\": 1.50,\n  \"emptyArr\": [],\n  \"emptyObj\": {}\n}";
        let res = process_json(input, JsonMode::Minify, JsonOptions::default());
        assert_eq!(
            res,
            JsonResult::Formatted {
                text: r#"{"big":900719925474099312345,"dec":1.50,"emptyArr":[],"emptyObj":{}}"#
                    .to_string(),
                line_count: 1,
            }
        );
    }

    #[test]
    fn sorts_keys_recursively_when_enabled() {
        let input = r#"{"b":{"d":1,"c":2},"a":3}"#;
        let res = process_json(
            input,
            JsonMode::Minify,
            JsonOptions {
                indent: JsonIndent::TwoSpaces,
                sort_keys: true,
            },
        );
        assert_eq!(
            res,
            JsonResult::Formatted {
                text: r#"{"a":3,"b":{"c":2,"d":1}}"#.to_string(),
                line_count: 1,
            }
        );
    }

    #[test]
    fn handles_unicode_escapes_and_surrogate_pairs() {
        let input = r#"{"emoji":"\uD83D\uDE80","quote":"a\"b\nc"}"#;
        let res = process_json(input, JsonMode::Minify, JsonOptions::default());
        assert_eq!(
            res,
            JsonResult::Formatted {
                text: "{\"emoji\":\"\u{1F680}\",\"quote\":\"a\\\"b\\nc\"}".to_string(),
                line_count: 1,
            }
        );
    }

    #[test]
    fn reports_trailing_comma_with_line_and_column() {
        let input = "{\n  \"a\": 1,\n}";
        match process_json(input, JsonMode::Format, JsonOptions::default()) {
            JsonResult::Error(err) => {
                assert_eq!(err.line, 2);
                assert_eq!(err.column, 9);
                assert!(err.message.contains("Trailing comma"));
                assert!(err.snippet.contains('^'));
            }
            other => panic!("expected error, got {:?}", other),
        }
    }

    #[test]
    fn rejects_leading_zero_and_trailing_tokens() {
        assert!(matches!(
            process_json("{\"n\": 01}", JsonMode::Format, JsonOptions::default()),
            JsonResult::Error(_)
        ));
        assert!(matches!(
            process_json("{\"a\": 1} extra", JsonMode::Format, JsonOptions::default()),
            JsonResult::Error(_)
        ));
    }

    #[test]
    fn returns_empty_for_whitespace_only_input() {
        assert_eq!(
            process_json("   \n\t  ", JsonMode::Format, JsonOptions::default()),
            JsonResult::Empty
        );
    }

    #[test]
    fn rejects_deeply_nested_json_without_stack_overflow() {
        let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        match process_json(&deep, JsonMode::Format, JsonOptions::default()) {
            JsonResult::Error(err) => assert!(err.message.contains("depth")),
            other => panic!("expected depth error, got {:?}", other),
        }
    }

    #[test]
    fn truncates_long_single_line_error_snippet() {
        let mut long_input = String::from("{\"k\":\"");
        long_input.push_str(&"a".repeat(10_000));
        long_input.push_str("\",}");
        match process_json(&long_input, JsonMode::Format, JsonOptions::default()) {
            JsonResult::Error(err) => {
                assert!(err.snippet.len() < 300);
                assert!(err.snippet.contains("..."));
                assert!(err.snippet.contains('^'));
            }
            other => panic!("expected error, got {:?}", other),
        }
    }
}
