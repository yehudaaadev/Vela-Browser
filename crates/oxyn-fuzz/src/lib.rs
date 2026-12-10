//! Stable-toolchain mutation harness for Oxyn's hand-written parsers.
//!
//! `cargo fuzz`/libFuzzer needs a nightly toolchain, which this machine does not have.
//! Instead of shipping only unverifiable nightly targets, each parser crate keeps a
//! deterministic, seeded mutation test (dev-dependency on this crate) that mangles a small
//! valid "seed corpus" with a fixed PRNG and feeds the results to the same pure functions
//! under `cargo test`. It is a regression net, not a proof: it catches the common crash
//! classes (byte-slice index panics, malformed-length underflows, non-UTF-8 escapes) on
//! stable Rust, and it runs on every build.
//!
//! The nightly-only libFuzzer targets for the CEF-free parsers live in `fuzz/`.

/// Deterministic xorshift64 PRNG. Same seed, same sequence, on every platform.
#[derive(Debug, Clone)]
pub struct XorShift {
    state: u64,
}

impl XorShift {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    /// Next pseudo-random u64.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Uniform integer in `[0, n)`. `n == 0` yields 0.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }
}

/// Deterministically mangles `input` into `rounds` mutated UTF-8 variants.
///
/// Mutations: delete a byte, flip a byte, insert a random byte, and truncate. Bytes are
/// drawn from a fixed pool of parser-relevant characters (quotes, brackets, slashes,
/// CRLF, high-bit) plus raw PRNG bytes. The result is lossily re-encoded to UTF-8 so the
/// output is always a valid `&str` the parser under test can accept.
pub fn mutate(input: &str, seed: u64, rounds: usize) -> Vec<String> {
    let bytes = input.as_bytes().to_vec();
    let mut rng = XorShift::new(seed);
    let pool: &[u8] = b"\"'<>[]{}=:/?#&\\ \r\n\t\x00\x7f\xff";
    let mut out = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let mut v = bytes.clone();
        let ops = 1 + rng.below(4);
        for _ in 0..ops {
            match rng.below(4) {
                0 => {
                    // delete
                    if !v.is_empty() {
                        v.remove(rng.below(v.len()));
                    }
                }
                1 => {
                    // flip
                    if !v.is_empty() {
                        let i = rng.below(v.len());
                        v[i] ^= 0x01;
                    }
                }
                2 => {
                    // insert from the targeted pool
                    let i = rng.below(v.len() + 1);
                    let b = pool[rng.below(pool.len())];
                    v.insert(i, b);
                }
                _ => {
                    // truncate
                    let keep = rng.below(v.len() + 1);
                    v.truncate(keep);
                }
            }
        }
        out.push(String::from_utf8_lossy(&v).into_owned());
    }
    out
}
