//! Incremental ANSI escape sequence scanner.
//!
//! The scanner works on raw bytes so it can sit behind a `BufReader` without
//! assuming the stream is valid UTF-8. Each call to [`Scanner::push`] resumes
//! where the previous chunk stopped, which matters when a sequence straddles a
//! buffer boundary.

/// Scanner states for the small ANSI grammar this crate accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Ordinary printable bytes.
    Text,
    /// Saw `ESC`, waiting for the sequence introducer.
    Escape,
    /// Inside a control sequence (`ESC [ ... final`).
    Csi,
    /// Inside an operating system command (`ESC ] ...`).
    Osc,
    /// Saw `ESC` inside an OSC payload, maybe a string terminator.
    OscEscape,
}

/// Totals gathered while scanning one stream.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Complete sequences that were removed.
    pub sequences: u64,
    /// Bytes swallowed by those sequences.
    pub bytes_removed: u64,
    /// Sequences still open when the stream ended.
    pub unterminated: u64,
}

/// Stateful stripper for one logical stream.
pub struct Scanner {
    state: State,
    counts: Counts,
}

impl Default for Scanner {
    fn default() -> Self {
        Self::new()
    }
}

impl Scanner {
    /// Start a fresh scan.
    pub fn new() -> Self {
        Self { state: State::Text, counts: Counts::default() }
    }

    /// Snapshot of the counters so far.
    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// True while a sequence is still being consumed.
    pub fn in_sequence(&self) -> bool {
        self.state != State::Text
    }

    /// Strip `input`, pushing visible bytes onto `out`.
    pub fn push(&mut self, input: &[u8], out: &mut Vec<u8>) {
        for &byte in input {
            match self.state {
                State::Text => {
                    if byte == 0x1b {
                        self.state = State::Escape;
                        self.counts.bytes_removed += 1;
                    } else {
                        out.push(byte);
                    }
                }
                State::Escape => {
                    self.counts.bytes_removed += 1;
                    match byte {
                        b'[' => self.state = State::Csi,
                        b']' => self.state = State::Osc,
                        _ => {
                            // Two byte escapes such as `ESC (B` end here.
                            self.state = State::Text;
                            self.counts.sequences += 1;
                        }
                    }
                }
                State::Csi => {
                    self.counts.bytes_removed += 1;
                    if (0x40..=0x7e).contains(&byte) {
                        self.state = State::Text;
                        self.counts.sequences += 1;
                    }
                }
                State::Osc => {
                    self.counts.bytes_removed += 1;
                    if byte == 0x07 {
                        self.state = State::Text;
                        self.counts.sequences += 1;
                    } else if byte == 0x1b {
                        self.state = State::OscEscape;
                    }
                }
                State::OscEscape => {
                    self.counts.bytes_removed += 1;
                    if byte == b'\\' {
                        self.state = State::Text;
                        self.counts.sequences += 1;
                    } else {
                        self.state = State::Osc;
                    }
                }
            }
        }
    }

    /// Close the stream and report the final counters.
    pub fn finish(mut self) -> Counts {
        if self.state != State::Text {
            self.counts.unterminated += 1;
            self.state = State::Text;
        }
        self.counts
    }
}

/// Convenience wrapper for whole-slice stripping.
pub fn strip_slice(input: &[u8]) -> (Vec<u8>, Counts) {
    let mut scanner = Scanner::new();
    let mut out = Vec::with_capacity(input.len());
    scanner.push(input, &mut out);
    let counts = scanner.finish();
    (out, counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_sgr_sequences() {
        let (text, counts) = strip_slice(b"\x1b[31merror\x1b[0m");
        assert_eq!(String::from_utf8(text).unwrap(), "error");
        assert_eq!(counts.sequences, 2);
    }

    #[test]
    fn keeps_plain_text() {
        let (text, counts) = strip_slice(b"plain log line");
        assert_eq!(String::from_utf8(text).unwrap(), "plain log line");
        assert_eq!(counts.sequences, 0);
        assert_eq!(counts.bytes_removed, 0);
    }

    #[test]
    fn splits_across_chunks() {
        let mut scanner = Scanner::new();
        let mut out = Vec::new();
        scanner.push(b"a\x1b[3", &mut out);
        assert!(scanner.in_sequence());
        scanner.push(b"1mb", &mut out);
        let counts = scanner.finish();
        assert_eq!(String::from_utf8(out).unwrap(), "ab");
        assert_eq!(counts.sequences, 1);
    }

    #[test]
    fn reports_unterminated_tail() {
        let (_, counts) = strip_slice(b"tail\x1b[");
        assert_eq!(counts.unterminated, 1);
        assert_eq!(counts.sequences, 0);
    }

    #[test]
    fn handles_osc_title() {
        let (text, counts) = strip_slice(b"\x1b]0;title\x07body");
        assert_eq!(String::from_utf8(text).unwrap(), "body");
        assert_eq!(counts.sequences, 1);
    }
}
