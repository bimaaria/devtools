use base64::engine::general_purpose::{
    STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD,
};
use base64::Engine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Encode,
    Decode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Standard,
    UrlSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecOptions {
    pub variant: Variant,
    pub padding: bool,
    pub ignore_whitespace: bool,
}

impl Default for CodecOptions {
    fn default() -> Self {
        Self {
            variant: Variant::Standard,
            padding: true,
            ignore_whitespace: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionResult {
    Empty,
    Text(String),
    Binary {
        bytes: Vec<u8>,
        hex_preview: String,
    },
    Error(String),
}

pub fn encode_bytes(input: &[u8], options: CodecOptions) -> String {
    match (options.variant, options.padding) {
        (Variant::Standard, true) => STANDARD.encode(input),
        (Variant::Standard, false) => STANDARD_NO_PAD.encode(input),
        (Variant::UrlSafe, true) => URL_SAFE.encode(input),
        (Variant::UrlSafe, false) => URL_SAFE_NO_PAD.encode(input),
    }
}

pub fn decode_to_bytes(input: &str, options: CodecOptions) -> Result<Vec<u8>, String> {
    let cleaned: String = if options.ignore_whitespace {
        input.chars().filter(|c| !c.is_whitespace()).collect()
    } else {
        input.to_string()
    };

    if cleaned.is_empty() {
        return Ok(Vec::new());
    }

    let decoded = match (options.variant, options.padding) {
        (Variant::Standard, true) => STANDARD.decode(&cleaned),
        (Variant::Standard, false) => STANDARD_NO_PAD.decode(&cleaned),
        (Variant::UrlSafe, true) => URL_SAFE.decode(&cleaned),
        (Variant::UrlSafe, false) => URL_SAFE_NO_PAD.decode(&cleaned),
    };

    decoded.map_err(|err| format_decode_error(&err, options.variant))
}

pub fn convert_text(input: &str, mode: Mode, options: CodecOptions) -> ConversionResult {
    if input.is_empty() {
        return ConversionResult::Empty;
    }

    match mode {
        Mode::Encode => ConversionResult::Text(encode_bytes(input.as_bytes(), options)),
        Mode::Decode => match decode_to_bytes(input, options) {
            Ok(bytes) if bytes.is_empty() => ConversionResult::Empty,
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => ConversionResult::Text(text),
                Err(err) => {
                    let raw = err.into_bytes();
                    let hex_preview = format_hex_preview(&raw, 256);
                    ConversionResult::Binary {
                        bytes: raw,
                        hex_preview,
                    }
                }
            },
            Err(message) => ConversionResult::Error(message),
        },
    }
}

pub fn convert_file_bytes(bytes: &[u8], options: CodecOptions) -> ConversionResult {
    if bytes.is_empty() {
        return ConversionResult::Empty;
    }
    ConversionResult::Text(encode_bytes(bytes, options))
}

fn format_decode_error(err: &base64::DecodeError, variant: Variant) -> String {
    match err {
        base64::DecodeError::InvalidByte(offset, byte) => {
            let hint = match variant {
                Variant::Standard if *byte == b'-' || *byte == b'_' => {
                    " Try switching to URL-Safe variant."
                }
                Variant::UrlSafe if *byte == b'+' || *byte == b'/' => {
                    " Try switching to Standard variant."
                }
                _ => "",
            };
            if byte.is_ascii_graphic() {
                format!(
                    "Invalid Base64 character '{}' at position {}.{}",
                    *byte as char,
                    offset + 1,
                    hint
                )
            } else {
                format!(
                    "Invalid byte 0x{:02X} at position {}.{}",
                    byte,
                    offset + 1,
                    hint
                )
            }
        }
        base64::DecodeError::InvalidLength(len) => {
            format!("Invalid Base64 length ({} characters). Input appears incomplete.", len)
        }
        base64::DecodeError::InvalidLastSymbol(offset, byte) => {
            format!(
                "Invalid trailing Base64 symbol '{}' at position {}.",
                *byte as char,
                offset + 1
            )
        }
        base64::DecodeError::InvalidPadding => {
            "Invalid Base64 padding ('='). Check the end of the string.".to_string()
        }
    }
}

pub fn format_hex_preview(bytes: &[u8], max_bytes: usize) -> String {
    let slice = &bytes[..bytes.len().min(max_bytes)];
    let mut out = String::new();
    for (row_idx, chunk) in slice.chunks(16).enumerate() {
        if row_idx > 0 {
            out.push('\n');
        }
        out.push_str(&format!("{:04X}  ", row_idx * 16));
        for (i, b) in chunk.iter().enumerate() {
            if i == 8 {
                out.push(' ');
            }
            out.push_str(&format!("{:02X} ", b));
        }
        for i in chunk.len()..16 {
            if i == 8 {
                out.push(' ');
            }
            out.push_str("   ");
        }
        out.push(' ');
        for b in chunk {
            if b.is_ascii_graphic() || *b == b' ' {
                out.push(*b as char);
            } else {
                out.push('.');
            }
        }
    }
    if bytes.len() > max_bytes {
        out.push_str(&format!(
            "\n\n... ({} more bytes omitted)",
            bytes.len() - max_bytes
        ));
    }
    out
}

pub fn format_byte_size(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if (bytes as f64) < MB {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{:.2} MB", bytes as f64 / MB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_standard_utf8() {
        let opts = CodecOptions::default();
        let text = "Hello, offline world! 123 +/= 日本語";
        let encoded = convert_text(text, Mode::Encode, opts);
        let encoded_str = match encoded {
            ConversionResult::Text(s) => s,
            other => panic!("expected text, got {:?}", other),
        };
        assert_eq!(
            convert_text(&encoded_str, Mode::Decode, opts),
            ConversionResult::Text(text.to_string())
        );
    }

    #[test]
    fn url_safe_and_no_padding() {
        let opts = CodecOptions {
            variant: Variant::UrlSafe,
            padding: false,
            ignore_whitespace: true,
        };
        let encoded = encode_bytes(&[0xfb, 0xff, 0xfe], opts);
        assert!(!encoded.contains('+'));
        assert!(!encoded.contains('/'));
        assert!(!encoded.contains('='));
        assert_eq!(decode_to_bytes(&encoded, opts).unwrap(), vec![0xfb, 0xff, 0xfe]);
    }

    #[test]
    fn decode_ignores_newlines_and_spaces() {
        let opts = CodecOptions::default();
        let res = convert_text("SGVs\nbG8g\nV29y bGQ=", Mode::Decode, opts);
        assert_eq!(res, ConversionResult::Text("Hello World".to_string()));
    }

    #[test]
    fn decode_reports_invalid_character_with_hint() {
        let opts = CodecOptions {
            variant: Variant::Standard,
            padding: true,
            ignore_whitespace: true,
        };
        match convert_text("ab-c", Mode::Decode, opts) {
            ConversionResult::Error(msg) => assert!(msg.contains("URL-Safe")),
            other => panic!("expected error, got {:?}", other),
        }
    }

    #[test]
    fn decode_binary_returns_binary_result() {
        let opts = CodecOptions::default();
        let encoded = encode_bytes(&[0xFF, 0xD8, 0xFF, 0xE0], opts);
        match convert_text(&encoded, Mode::Decode, opts) {
            ConversionResult::Binary { bytes, hex_preview } => {
                assert_eq!(bytes, vec![0xFF, 0xD8, 0xFF, 0xE0]);
                assert!(hex_preview.contains("FF D8 FF E0"));
            }
            other => panic!("expected binary, got {:?}", other),
        }
    }

    #[test]
    fn decode_rejects_invalid_trailing_padding() {
        let opts = CodecOptions {
            variant: Variant::Standard,
            padding: true,
            ignore_whitespace: true,
        };
        assert!(matches!(
            convert_text("SGVsbG8====", Mode::Decode, opts),
            ConversionResult::Error(_)
        ));
    }
}
