//! Fuzz the HTTP chunked-transfer decoder (MCP stdio bridge).

#![no_main]
use libfuzzer_sys::fuzz_target;
use oxyn_mcp_stdio::decode_chunked;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    let _ = decode_chunked(input);
});
