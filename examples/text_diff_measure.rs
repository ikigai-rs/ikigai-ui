//! Measure the maximum-size, disjoint line comparison in a release build.
use ikigai_ui::text_diff::{compare, MAX_BYTES, MAX_LINES};
use std::time::Instant;

fn main() {
    // Distribute the extra bytes across the first lines. Only the last byte before LF differs.
    let document = |suffix: char| {
        let mut text = String::with_capacity(MAX_BYTES);
        for i in 0..MAX_LINES {
            let width = MAX_BYTES / MAX_LINES + usize::from(i < MAX_BYTES % MAX_LINES);
            text.push_str(&"x".repeat(width - 2));
            text.push(suffix);
            text.push('\n');
        }
        text
    };
    let left = document('a');
    let right = document('b');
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
