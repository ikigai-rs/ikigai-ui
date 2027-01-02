//! Measure the maximum-size, disjoint line comparison in a release build.
#[path = "../tests/common/mod.rs"]
mod common;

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
    let kernel = common::comparison_host(result);
    let page = common::text(&kernel, "urn:demo:page:home", &[]);
    let total = start.elapsed();
    assert!(page.contains("Only the first 500 of 4,000 lines of this comparison are shown."));
    assert_eq!(page.matches("<th scope=\"row\"").count(), 500);
    println!("Comparison and full HTML page: {total:?}");
    assert!(total.as_millis() < 400, "page exceeded 400 ms");
}
