//! Measure the maximum-size, disjoint line comparison in a release build.
use ikigai_ui::text_diff::{compare, MAX_BYTES, MAX_LINES};
use std::time::Instant;

fn main() {
    // Each line is 256 bytes including LF. Long common prefixes exercise line equality.
    let left = format!("{}a\n", "x".repeat(254)).repeat(MAX_LINES);
    let right = format!("{}b\n", "x".repeat(254)).repeat(MAX_LINES);
    assert_eq!(left.len(), MAX_BYTES);
    assert_eq!(right.len(), MAX_BYTES);
    let start = Instant::now();
    let result = compare(&left, &right).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(result.rows.len(), MAX_LINES * 2);
    println!(
        "{} bytes and {} lines per document: {:?}",
        MAX_BYTES, MAX_LINES, elapsed
    );
    assert!(elapsed.as_millis() < 100, "comparison exceeded 100 ms");
}
