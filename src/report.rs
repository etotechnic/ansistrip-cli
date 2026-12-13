//! Rendering of the post-scan summary.
//!
//! The summary is plain `key: value` text with no colour of its own, so it can
//! be piped into a log aggregator without a second stripping pass.

use crate::scan::Counts;

/// Percentage of the input stream that the scanner removed.
pub fn removed_percent(counts: Counts, input_bytes: u64) -> f64 {
    if input_bytes == 0 {
        return 0.0;
    }
    counts.bytes_removed as f64 * 100.0 / input_bytes as f64
}

/// Render the summary block for one scanned stream.
pub fn render(counts: Counts, input_bytes: u64, label: &str) -> String {
    let kept = input_bytes.saturating_sub(counts.bytes_removed);
    let mut out = String::new();
    out.push_str("source: ");
    out.push_str(label);
    out.push('\n');
    out.push_str(&format!("bytes in: {input_bytes}\n"));
    out.push_str(&format!("bytes out: {kept}\n"));
    out.push_str(&format!("sequences: {}\n", counts.sequences));
    out.push_str(&format!(
        "removed: {} bytes ({:.1}%)\n",
        counts.bytes_removed,
        removed_percent(counts, input_bytes)
    ));
    if counts.unterminated > 0 {
        out.push_str(&format!("unterminated: {}\n", counts.unterminated));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(sequences: u64, removed: u64, unterminated: u64) -> Counts {
        Counts { sequences, bytes_removed: removed, unterminated }
    }

    #[test]
    fn renders_all_lines() {
        let text = render(counts(2, 9, 0), 30, "log.txt");
        assert!(text.contains("source: log.txt"));
        assert!(text.contains("bytes out: 21"));
        assert!(text.contains("removed: 9 bytes (30.0%)"));
        assert!(!text.contains("unterminated"));
    }

    #[test]
    fn empty_stream_has_no_percentage() {
        assert_eq!(removed_percent(counts(0, 0, 0), 0), 0.0);
    }

    #[test]
    fn unterminated_line_appears_when_needed() {
        let text = render(counts(1, 4, 1), 20, "<stdin>");
        assert!(text.contains("unterminated: 1"));
    }
}
