//! Shared helpers for the Oxyn MCP stdio bridge.
//!
//! Kept in a library (rather than inside the binary) so the parser can be fuzzed
//! on a nightly toolchain via `crates/oxyn-fuzz`.

/// Decodes an HTTP/1.1 chunked-transfer body.
///
/// Stops at the first malformed chunk instead of panicking, so a hostile or
/// truncated response can never crash the bridge.
pub fn decode_chunked(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input.as_bytes();
    while let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
        let len_line = std::str::from_utf8(&rest[..pos]).unwrap_or("");
        let after_len = &rest[pos + 2..];
        let hex_len = len_line.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(hex_len, 16) else {
            break;
        };
        if len == 0 || after_len.len() < len {
            break;
        }
        // Slice bytes, not str: a chunk length may land mid-UTF-8 sequence.
        out.push_str(&String::from_utf8_lossy(&after_len[..len]));
        rest = match after_len[len..].strip_prefix(b"\r\n") {
            Some(next) => next,
            None => &after_len[len..],
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunked_decoding_works() {
        let raw = "5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(decode_chunked(raw), "hello world");
    }

    #[test]
    fn malformed_chunks_stop_instead_of_panicking() {
        assert_eq!(decode_chunked("zz\r\nhello"), "");
        assert_eq!(decode_chunked("5\r\nhi"), "");
        assert_eq!(decode_chunked(""), "");
        assert_eq!(decode_chunked("0\r\n\r\n"), "");
    }

    #[test]
    fn chunk_length_landing_mid_utf8_does_not_panic() {
        // 2 bytes of a 3-byte UTF-8 sequence: slicing the &str would panic.
        let s = "2\r\n\u{20AC}\u{20AC}\r\n0\r\n\r\n";
        assert_eq!(decode_chunked(s), "\u{FFFD}");
    }

    #[test]
    fn chunked_decoder_survives_seeded_mutations() {
        let seed = "5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        for mutant in oxyn_fuzz::mutate(seed, 0x5EED_0004, 512) {
            let _ = decode_chunked(&mutant);
        }
    }
}
