//! The memory report's count of what tree-sitter holds ([`flux_syntax::tree_sitter_memory`], release
//! 0.9.0) agrees with the heap: a big file's tree, parsed with the counting on, is what the heap
//! grew by, and the count goes back when the tree is gone. A binary of its own: the counting must
//! start before anything touches tree-sitter.

mod common;

use common::language_by_name;
use flux_core::Rope;
use flux_syntax::Syntax;

#[test]
fn the_count_is_what_the_heap_holds_for_trees() {
    flux_syntax::count_tree_sitter_memory();
    let rust = language_by_name("rust").unwrap();
    let source = include_str!("../src/model/syntax.rs").repeat(12);
    let text = Rope::from_str(&source);
    // The query and the grammar's first parse out of the way: only the tree is measured.
    let mut warm = Syntax::new(rust.clone());
    let job = warm.parse_job(&Rope::from_str("fn main() {}\n")).unwrap();
    assert!(warm.finish(job.run()));

    let heap = || flux_platform::memory::heap_in_use().unwrap() as i64;
    let counted = || flux_syntax::tree_sitter_memory().unwrap() as i64;
    let (heap_before, counted_before) = (heap(), counted());
    let mut syntax = Syntax::new(rust);
    let job = syntax.parse_job(&text).unwrap();
    assert!(syntax.finish(job.run()));
    let heap_grew = heap() - heap_before;
    let counted_grew = counted() - counted_before;
    eprintln!(
        "source {} KB: heap +{} KB, tree-sitter +{} KB",
        source.len() / 1024,
        heap_grew / 1024,
        counted_grew / 1024
    );
    assert!(
        counted_grew > source.len() as i64 * 10,
        "a tree takes tens of bytes a byte of source: {counted_grew}"
    );
    // The parse's own Rust side (the job, the result) is small beside the tree.
    let share = counted_grew as f64 / heap_grew as f64;
    assert!(
        (0.9..=1.02).contains(&share),
        "tree-sitter's count is {share:.3} of what the heap grew by"
    );

    drop(syntax);
    let freed = counted_before + counted_grew - counted();
    assert!(
        freed as f64 >= counted_grew as f64 * 0.98,
        "the count goes back with the tree: {freed} of {counted_grew}"
    );
}
