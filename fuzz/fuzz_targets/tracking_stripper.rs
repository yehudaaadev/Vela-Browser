//! Fuzz the tracking-parameter stripper (URL parser).

#![no_main]
use libfuzzer_sys::fuzz_target;
use oxyn_adblock::strip_tracking_params;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    let _ = strip_tracking_params(input);
});
