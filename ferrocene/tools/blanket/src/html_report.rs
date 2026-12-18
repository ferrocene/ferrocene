use std::cmp::Reverse;
use std::collections::{HashSet, VecDeque};
use std::iter::Peekable;
use std::ops::Range;
use std::path::Path;

use llvm_profparser::SourceLocation;
use maud::{DOCTYPE, PreEscaped};

use crate::{Annotated, ColumnRange, FunctionCoverage, FunctionCoverageStatus, LineCoverageStatus};

const CSS: &str = include_str!("../assets/html_report.css");
const JS: &str = include_str!("../assets/html_report.js");

pub(crate) fn generate(
    coverage: &[FunctionCoverage],
    sources: &Path,
) -> anyhow::Result<PreEscaped<std::string::String>> {
    let mut functions = Vec::with_capacity(coverage.len());
    for function in coverage {
        let fragment = generate_function(function, sources)?;
        functions.push(fragment);
    }

    let mut num_lines_tested: usize = 0;
    let mut num_lines_untested: usize = 0;
    let mut num_branches_tested: usize = 0;
    let mut num_branches_untested: usize = 0;
    let mut fully_tested = vec![];
    let mut partially_tested = vec![];
    let mut fully_untested = vec![];
    let mut fully_ignored = vec![];
    for function in coverage {
        match function.status {
            FunctionCoverageStatus::FullyTested => fully_tested.push(function),
            FunctionCoverageStatus::PartiallyTested => partially_tested.push(function),
            FunctionCoverageStatus::FullyUntested => fully_untested.push(function),
            FunctionCoverageStatus::FullyIgnored => fully_ignored.push(function),
        };

        for (_, status) in &function.lines.lines {
            match status {
                LineCoverageStatus::Tested => num_lines_tested += 1,
                LineCoverageStatus::Untested | LineCoverageStatus::Annotated => {
                    num_lines_untested += 1
                }
                LineCoverageStatus::Ignored => (),
            }
        }

        num_branches_tested += function.branches.tested;
        num_branches_untested += function.branches.untested + function.branches.annotated;
    }
    assert_eq!(
        fully_tested.len() + partially_tested.len() + fully_untested.len() + fully_ignored.len(),
        coverage.len()
    );

    let fully_tested_class = FunctionCoverageStatus::FullyTested.to_css_class();
    let partially_tested_class = FunctionCoverageStatus::PartiallyTested.to_css_class();
    let fully_untested_class = FunctionCoverageStatus::FullyUntested.to_css_class();
    let fully_ignored_class = FunctionCoverageStatus::FullyIgnored.to_css_class();

    let total_lines = num_lines_tested + num_lines_untested;
    let total_branches = num_branches_tested + num_branches_untested;
    // Don't generate a report if there's nothing to report on: this means that something went wrong
    // when coverage was measured.
    anyhow::ensure!(total_lines > 0, "coverage data has no lines");
    // A small program may consist of branchless functions only
    if total_branches == 0 {
        eprintln!(
            "warning: coverage data has no branches, were the binaries built with `-Zcoverage-options=condition`?"
        );
    }
    let summary = maud::html!(
        header {
            div class="header-title" {
                h1 { "Core library line coverage report" }
                a href="../index.html" { "Go back to the documentation index" }
            }
            div class="search-bar" {
                    input type="text" name = "search-bar" placeholder = "Regex Search ...";
                    " "
                    button name="search-button" { "Search" }
            }
        }
        div class="coverage-summary" {
            h1 class="line-coverage" {
                (format_coverage(num_lines_tested, total_lines, "lines"))
            }
            h1 class="branch-coverage" {
                (format_coverage(num_branches_tested, total_branches, "branches"))
            }
        }
        div class="instructions" {
            "Below is a list of all functions within the certified subset. Use the expander to review line coverage of any function."
            br {}
            "To filter for specific coverage status, select below:"
        }
        div class="picker-buttons" {
                button class=(fully_tested_class) data-filter=(fully_tested_class) {
                    span class="count" { (fully_tested.len()) } " Fully Tested"
                }
                button class=(partially_tested_class) data-filter=(partially_tested_class) {
                    span class="count" { (partially_tested.len()) } " Partially Tested"
                }
                button class=(fully_untested_class) data-filter=(fully_untested_class) {
                    span class="count" { (fully_untested.len()) } " Fully Untested"
                }
                button class=(fully_ignored_class) data-filter=(fully_ignored_class) {
                    span class="count" { (fully_ignored.len()) } " Fully Ignored"
                }
        }
        div class="misc-checkboxes" {
                input type="checkbox" name="annotated-checkbox" unchecked;
                "count annotated lines as tested"
        }
    );

    let sections = [
        generate_section(FunctionCoverageStatus::PartiallyTested, partially_tested, sources)?,
        generate_section(FunctionCoverageStatus::FullyUntested, fully_untested, sources)?,
        generate_section(FunctionCoverageStatus::FullyTested, fully_tested, sources)?,
        generate_section(FunctionCoverageStatus::FullyIgnored, fully_ignored, sources)?,
    ];

    let html = maud::html!(
        (DOCTYPE)
        html {
            head {
                style {
                    (PreEscaped(CSS))
                }
            }
            body {
                (summary)
                div class="functions" {
                    @for section in sections {
                        (section)
                    }
                }
                script defer=(true) {
                    (PreEscaped(JS))
                }
            }
        }
    );
    Ok(html)
}

fn format_coverage(tested: usize, total: usize, unit: &str) -> String {
    if total == 0 {
        return format!("n/a (0/0 {unit})");
    }
    // Round down, so that incomplete coverage is never shown as 100%.
    let hundredths = tested * 10_000 / total;
    format!("{}.{:02}% ({tested}/{total} {unit})", hundredths / 100, hundredths % 100)
}

fn generate_section(
    status: FunctionCoverageStatus,
    functions: Vec<&FunctionCoverage>,
    sources: &Path,
) -> std::io::Result<PreEscaped<std::string::String>> {
    let mut fragments = Vec::with_capacity(functions.len());
    for function in &functions {
        assert_eq!(function.status, status);
        let fragment = generate_function(function, sources)?;
        fragments.push(fragment);
    }

    let class = status.to_css_class();
    let human = status.to_human();
    let section = maud::html!(
        section class=(class) data-status=(class)  {
            h1 { span class="count" { (functions.len()) } " " (human) }
            div class="list" {
                @for fragment in fragments {
                    (fragment)
                }
            }
        }
    );
    Ok(section)
}

fn generate_function(
    function: &FunctionCoverage,
    sources: &Path,
) -> std::io::Result<PreEscaped<std::string::String>> {
    let line_coverage = &function.lines.lines;
    let source_path = sources.join(&function.relative_path);
    let file = std::fs::read_to_string(&source_path)?;

    let mut class_set = HashSet::new();
    let function_css_class = function.status.to_css_class();

    class_set.insert(function_css_class);

    let mut lines = Vec::with_capacity(line_coverage.len());
    let mut tested_lines = 0;
    let mut untested_lines = 0;
    let mut annotated_lines = 0;
    let mut ignored_lines = 0;
    for (linenum, line) in file.lines().enumerate() {
        let linenum = linenum + 1; // `enumerate()` starts at 0, lines start at 1.
        let maybe_line =
            line_coverage.iter().find(|(covered_linenum, _)| linenum == *covered_linenum);
        if let Some((actual_linenum, status)) = maybe_line {
            lines.push((actual_linenum, line, status));
            match status {
                LineCoverageStatus::Tested => tested_lines += 1,
                LineCoverageStatus::Untested => untested_lines += 1,
                LineCoverageStatus::Annotated => annotated_lines += 1,
                LineCoverageStatus::Ignored => ignored_lines += 1,
            }
        }
    }

    match function.annotated {
        Annotated::Fully => {
            class_set.insert("annotation");
        }
        Annotated::Partially => {
            class_set.insert("partial-annotation");
        }
        _ => (),
    }

    let filename = function.relative_path.display();
    let html = maud::html!(
        details class=(class_set.into_iter().collect::<Vec<_>>().join(" ")) data-status=(function_css_class) {
            summary tested-lines=(tested_lines) untested-lines=(untested_lines) annotated-lines=(annotated_lines) ignored-lines=(ignored_lines) branch-tested=(function.branches.tested) branch-untested=(function.branches.untested) branch-annotated=(function.branches.annotated) {
                code {
                    (function.source_name)
                }
            }
            div {
                div {
                    "File: " (filename)
                }
                code {
                    pre {
                        @for (linenum, line, status) in lines {
                            @match status {
                                LineCoverageStatus::Tested => span class="line line-tested" data-filename=(filename) data-linenum=(linenum) {
                                    (segments_markup(&line_segments(line, function.regions.get(linenum)), false))
                                    "\n"
                                },
                                LineCoverageStatus::Untested => span class="line line-untested" data-filename=(filename) data-linenum=(linenum) {
                                    (segments_markup(&line_segments(line, function.regions.get(linenum)), true))
                                    "\n"
                                },
                                LineCoverageStatus::Annotated => span class="line line-annotated" data-filename=(filename) data-linenum=(linenum) {
                                    (segments_markup(&line_segments(line, function.regions.get(linenum)), false))
                                    "\n"
                                },
                                LineCoverageStatus::Ignored => span class="line line-ignored" data-filename=(filename) data-linenum=(linenum) {
                                    // A line can have branches even if none of its code is counted. Example:
                                    //
                                    // ```rust
                                    // if let Some(_)
                                    //     = v {
                                    // ```
                                    //
                                    // In that case the `if` line will only have a `Branch` region
                                    // and will show up as a white line in the report, but it will still have branch indicators.
                                    (segments_markup(&line_segments(line, function.regions.get(linenum)), false))
                                    "\n"
                                },
                            }
                        }
                    }
                }
            }
        }
    );
    Ok(html)
}

/// How a piece of a line is highlighted
#[derive(Debug, Clone, Copy, PartialEq)]
enum Highlight {
    Tested,
    Untested,
    /// Not part of any `Code` region (keywords, braces, etc.)
    Plain,
}

/// Per-byte highlight for every byte in `line`
fn tested_mask(line: &str, regions: &[ColumnRange]) -> Vec<Highlight> {
    let len = line.len();
    let mut tested = vec![Highlight::Plain; len];

    // Wider regions first, narrower regions last
    // So if a wider region has hits but a smaller region within it is not hit
    // we show it as untested properly and not blindly assume that we cover it.
    // Only `Code` regions color the line.
    // `Branch` region determines the colors of branch markers only.
    let mut by_specificity: Vec<&ColumnRange> =
        regions.iter().filter(|range| range.is_code()).collect();
    by_specificity.sort_by_key(|range| {
        Reverse(range.end_col.unwrap_or(len + 1).saturating_sub(range.start_col))
    });

    for range in by_specificity {
        let highlight = if range.tested { Highlight::Tested } else { Highlight::Untested };
        tested[byte_range(line, range)].fill(highlight);
    }

    tested
}

/// Groups consecutive bytes with the same highlight into `(text, highlight)` runs.
fn chunk_runs(mask: &[Highlight], line: &str, offset: usize) -> Vec<(String, Highlight)> {
    let mut local_offset = 0;
    mask.chunk_by(|a, b| a == b)
        .map(|chunk| {
            let start = offset + local_offset;
            local_offset += chunk.len();
            (line[start..offset + local_offset].to_string(), chunk[0])
        })
        .collect()
}

/// Converts the 1-based columns of `range` into 0-based byte offsets within `line`.
///
/// Both `start_col` and `end_col` need shifting by one: `end_col` is already exclusive, but it is
/// also 1-based.
fn byte_range(line: &str, range: &ColumnRange) -> Range<usize> {
    let len = line.len();
    let start = floor_char_boundary(line, range.start_col.saturating_sub(1).min(len));
    let end = range.end_col.map_or(len, |end_col| end_col.saturating_sub(1).min(len));
    start..ceil_char_boundary(line, end).max(start)
}

fn floor_char_boundary(line: &str, index: usize) -> usize {
    (0..=index).rev().find(|&i| line.is_char_boundary(i)).unwrap_or(0)
}

fn ceil_char_boundary(line: &str, index: usize) -> usize {
    (index..=line.len()).find(|&i| line.is_char_boundary(i)).unwrap_or(line.len())
}

/// A piece of a rendered line
#[derive(Debug, PartialEq)]
enum LineSegment {
    Text(String, Highlight),
    /// `content` can itself contain branches, e.g. `foo(a && b) && c`.
    ///
    /// `counts` has the counts of every branch with this span, e.g. a macro can use the same
    /// tokens for two separate branches. It is empty if this is not the last part of the span:
    /// hits are only shown once, where the span ends.
    Branch {
        loc: SourceLocation,
        content: Vec<LineSegment>,
        counts: Vec<BranchCounts>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BranchCounts {
    true_count: i64,
    false_count: i64,
    annotated: bool,
    true_folded: bool,
    false_folded: bool,
}

struct BranchSpan {
    loc: SourceLocation,
    start: usize,
    end: usize,
    counts: Vec<BranchCounts>,
}

impl BranchSpan {
    /// Places outer branches before the branches nested in them.
    fn sort_key(&self) -> impl Ord + use<> {
        // Nested branches that span multiple lines can have identical parts on this line, so
        // compare whole branches as well.
        let SourceLocation { line_start, column_start, line_end, column_end } = self.loc;
        (
            (self.start, Reverse(self.end)),
            (line_start, column_start),
            Reverse((line_end, column_end)),
        )
    }
}

/// All branches on this line, with outer branches placed before the branches nested in them.
fn branch_spans_for_line(line: &str, regions: &[ColumnRange]) -> Vec<BranchSpan> {
    let mut spans: Vec<BranchSpan> = regions
        .iter()
        .filter_map(|range| {
            let mut branches = range.regions.iter().filter(|info| info.is_branch()).peekable();
            branches.peek()?;
            let Range { start, end } = byte_range(line, range);
            // A branch that started on a previous line shouldn't include the indentation.
            let text = &line[start..end];
            let start = start + (text.len() - text.trim_start().len());
            let counts = if range.end_col.is_some() {
                branches
                    .map(|info| BranchCounts {
                        true_count: info.true_count,
                        false_count: info.false_count.unwrap_or_default(),
                        annotated: range.annotated,
                        true_folded: info.true_folded,
                        false_folded: info.false_folded,
                    })
                    .collect()
            } else {
                vec![]
            };
            Some(BranchSpan { loc: range.loc.clone(), start, end, counts })
        })
        .filter(|span| span.start < span.end)
        .collect();
    spans.sort_by_key(BranchSpan::sort_key);
    split_overlapping(line, spans)
}

/// Branches can partially overlap if they come from a macro that used the same tokens more than
/// once. For example, `chain!(a < b < c)` can expand to `a < b && b < c`, and both comparisons
/// include the same `b`.
///
/// HTML elements can't partially overlap, so split such branches into multiple parts.
fn split_overlapping(line: &str, sorted_spans: Vec<BranchSpan>) -> Vec<BranchSpan> {
    let mut pending = VecDeque::from(sorted_spans);
    let mut result = Vec::with_capacity(pending.len());
    // Where the branches that contain the current one end, from the outermost to the innermost.
    let mut enclosing_ends: Vec<usize> = vec![];
    while let Some(mut span) = pending.pop_front() {
        while enclosing_ends.last().is_some_and(|&end| end <= span.start) {
            enclosing_ends.pop();
        }
        if let Some(&outer_end) = enclosing_ends.last()
            && outer_end < span.end
        {
            let rest_len = line[outer_end..span.end].trim_start().len();
            if rest_len > 0 {
                let rest = BranchSpan {
                    loc: span.loc.clone(),
                    start: span.end - rest_len,
                    end: span.end,
                    // Only the last part of a branch shows its hits.
                    counts: std::mem::take(&mut span.counts),
                };
                let index = pending.partition_point(|other| other.sort_key() < rest.sort_key());
                pending.insert(index, rest);
            }
            span.end = outer_end;
        }
        enclosing_ends.push(span.end);
        result.push(span);
    }
    result
}

/// Splits a line into text segments
fn line_segments(line: &str, regions: Option<&Vec<ColumnRange>>) -> Vec<LineSegment> {
    let len = line.len();
    // A line without any coverage data, e.g. from a file missing from the profile, is untested.
    let Some(regions) = regions.filter(|regions| !regions.is_empty() && len > 0) else {
        return vec![LineSegment::Text(line.to_string(), Highlight::Untested)];
    };

    let mask = tested_mask(line, regions);
    let mut branch_spans = branch_spans_for_line(line, regions).into_iter().peekable();
    segments_in_range(line, &mask, 0..len, &mut branch_spans)
}

/// Splits a part of a line into text segments, taking the branches inside of it from `spans`.
fn segments_in_range(
    line: &str,
    mask: &[Highlight],
    bounds: Range<usize>,
    spans: &mut Peekable<impl Iterator<Item = BranchSpan>>,
) -> Vec<LineSegment> {
    let text_segments = |text: Range<usize>| {
        chunk_runs(&mask[text.clone()], line, text.start)
            .into_iter()
            .map(|(text, highlight)| LineSegment::Text(text, highlight))
    };

    let mut result = Vec::new();
    let mut pos = bounds.start;
    while let Some(span) = spans.next_if(|span| span.end <= bounds.end) {
        result.extend(text_segments(pos..span.start));
        pos = span.end;
        result.push(LineSegment::Branch {
            content: segments_in_range(line, mask, span.start..span.end, spans),
            loc: span.loc,
            counts: span.counts,
        });
    }
    result.extend(text_segments(pos..bounds.end));

    // There should be a space after `T F`
    let mut i = 0;
    while i < result.len() {
        if matches!(&result[i], LineSegment::Branch { counts, .. } if !counts.is_empty())
            && let Some(LineSegment::Text(text, _)) = result.get_mut(i + 1)
        {
            let trimmed = text.trim_start();
            if trimmed.is_empty() {
                result.remove(i + 1);
            } else if trimmed.len() != text.len() {
                *text = trimmed.to_string();
            }
        }
        i += 1;
    }

    result
}

/// `highlight_regions` controls whether tested and untested text is told apart.
fn segments_markup(segments: &[LineSegment], highlight_regions: bool) -> maud::Markup {
    maud::html!(
        @for segment in segments {
            @match segment {
                LineSegment::Text(text, highlight @ (Highlight::Tested | Highlight::Untested))
                    if highlight_regions =>
                {
                    @let content = text.trim_start();
                    (text[..text.len() - content.len()])
                    @if *highlight == Highlight::Tested {
                        span class="region-tested" { (content) }
                    } @else {
                        span class="region-untested" { (content) }
                    }
                },
                LineSegment::Text(text, _) => (text),
                LineSegment::Branch { loc, content, counts } => {
                    span class="branch-group" data-branch=(branch_id(loc)) {
                        span class="branch-text" { (segments_markup(content, highlight_regions)) }
                        @for counts in counts {
                            (branch_marker_markup(*counts))
                        }
                    }
                    @if !counts.is_empty() {
                        " "
                    }
                },
            }
        }
    )
}

/// Identifies all parts of a branch, so they can be highlighted together.
fn branch_id(loc: &SourceLocation) -> String {
    let SourceLocation { line_start, column_start, line_end, column_end } = loc;
    format!("{line_start}:{column_start}-{line_end}:{column_end}")
}

fn branch_marker_markup(counts: BranchCounts) -> maud::Markup {
    let BranchCounts { true_count, false_count, annotated, true_folded, false_folded } = counts;
    let status = |count, folded| match count {
        _ if folded => "folded",
        1.. => "tested",
        _ if annotated => "annotated",
        _ => "untested",
    };
    let title = |arm, count, folded| {
        if folded { format!("{arm}: folded") } else { format!("{arm}: {count}") }
    };
    let true_class = format!("branch-marker-true {}", status(true_count, true_folded));
    let false_class = format!("branch-marker-false {}", status(false_count, false_folded));
    maud::html!(
        span class="branch-marker" {
            span class=(true_class) title=(title("true", true_count, true_folded)) {}
            span class=(false_class) title=(title("false", false_count, false_folded)) {}
        }
    )
}

#[cfg(test)]
mod tests {
    use llvm_profparser::RegionKind;

    use super::*;
    use crate::{BranchCoverage, RegionInfo};

    /// Location of a region that starts on the first line.
    fn loc(start_col: usize, end_col: Option<usize>) -> SourceLocation {
        SourceLocation {
            line_start: 1,
            column_start: start_col,
            line_end: if end_col.is_some() { 1 } else { 2 },
            column_end: end_col.unwrap_or(1),
        }
    }

    fn range(start_col: usize, end_col: Option<usize>, tested: bool) -> ColumnRange {
        ColumnRange {
            start_col,
            end_col,
            tested,
            loc: loc(start_col, end_col),
            annotated: false,
            regions: vec![RegionInfo {
                kind: RegionKind::Code,
                true_count: tested as i64,
                false_count: None,
                true_folded: false,
                false_folded: false,
            }],
        }
    }

    fn branch_range(
        start_col: usize,
        end_col: Option<usize>,
        true_count: i64,
        false_count: i64,
    ) -> ColumnRange {
        ColumnRange {
            start_col,
            end_col,
            tested: true_count > 0,
            loc: loc(start_col, end_col),
            annotated: false,
            regions: vec![RegionInfo {
                kind: RegionKind::Branch,
                true_count,
                false_count: Some(false_count),
                true_folded: false,
                false_folded: false,
            }],
        }
    }

    #[test]
    fn no_regions_is_one_untested_run() {
        let segments = line_segments("    baz();", None);
        assert_eq!(
            segments,
            vec![LineSegment::Text("    baz();".to_string(), Highlight::Untested)]
        );
    }

    #[test]
    fn single_region_covering_whole_line() {
        let regions = vec![range(1, None, true)];
        let segments = line_segments("    baz();", Some(&regions));
        assert_eq!(segments, vec![LineSegment::Text("    baz();".to_string(), Highlight::Tested)]);
    }

    #[test]
    fn splits_covered_arm_from_uncovered_arm() {
        // `if cond { covered() } else { uncovered() }`
        let line = "if cond { covered() } else { uncovered() }";
        let regions = vec![
            range(1, Some(9), true),    // `if cond `
            range(9, Some(22), true),   // `{ covered() }`
            range(22, Some(28), true),  // ` else `
            range(28, Some(43), false), // `{ uncovered() }`
        ];
        let segments = line_segments(line, Some(&regions));
        assert_eq!(
            segments,
            vec![
                LineSegment::Text("if cond { covered() } else ".to_string(), Highlight::Tested),
                LineSegment::Text("{ uncovered() }".to_string(), Highlight::Untested),
            ]
        );
    }

    #[test]
    fn narrower_region_overrides_broader_untested_one() {
        // The whole line is nominally untested, but a nested, more specific region within it
        // was hit (e.g. a branch condition that runs even though the statement as a whole
        // never completes).
        let line = "    a && b";
        let regions = vec![
            range(1, None, false),   // whole line, untested
            range(5, Some(6), true), // `a`
        ];
        let segments = line_segments(line, Some(&regions));
        assert_eq!(
            segments,
            vec![
                LineSegment::Text("    ".to_string(), Highlight::Untested),
                LineSegment::Text("a".to_string(), Highlight::Tested),
                LineSegment::Text(" && b".to_string(), Highlight::Untested),
            ]
        );
    }

    #[test]
    fn out_of_range_columns_are_clamped_not_panicking() {
        let regions = vec![range(1, Some(9999), true)];
        let segments = line_segments("short", Some(&regions));
        assert_eq!(segments, vec![LineSegment::Text("short".to_string(), Highlight::Tested)]);
    }

    #[test]
    fn generate_function_highlights_uncovered_fragment_of_untested_line() {
        let dir = std::env::temp_dir().join(format!("blanket-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let relative_path = std::path::PathBuf::from("lib.rs");
        std::fs::write(
            dir.join(&relative_path),
            r"
fn f(cond: bool) {
    if cond { covered() } else { uncovered() }
}
"
            .trim(),
        )
        .unwrap();

        let mut regions = std::collections::BTreeMap::new();
        regions.insert(
            2,
            vec![
                range(5, Some(13), true),   // `if cond `
                range(13, Some(26), true),  // `{ covered() }`
                range(26, Some(32), true),  // ` else `
                range(32, Some(47), false), // `{ uncovered() }`
            ],
        );

        let lines = crate::LineCoverage {
            lines: vec![
                (1, LineCoverageStatus::Ignored),
                (2, LineCoverageStatus::Untested),
                (3, LineCoverageStatus::Ignored),
            ],
        };
        let function = FunctionCoverage::new(
            "f".to_string(),
            relative_path,
            lines,
            regions,
            Annotated::Not,
            BranchCoverage::default(),
        );

        let html = generate_function(&function, &dir).unwrap().into_string();
        std::fs::remove_dir_all(&dir).ok();

        assert!(html.contains("if cond { covered() } else "));
        assert!(html.contains(r#"<span class="region-untested">{ uncovered() }</span>"#));
        assert!(
            !html.contains(r#"<span class="region-untested">if cond { covered() } else </span>"#)
        );
    }

    #[test]
    fn branch_spans_cover_each_operand() {
        let line = "a && b";
        let regions = vec![
            branch_range(1, Some(2), 5, 3), // `a`
            branch_range(6, Some(7), 5, 0), // `b`
        ];
        let spans = branch_spans_for_line(line, &regions);
        let spans: Vec<_> = spans.into_iter().map(|s| (s.start, s.end, s.counts)).collect();
        assert_eq!(
            spans,
            vec![
                (
                    0,
                    1,
                    vec![BranchCounts {
                        true_count: 5,
                        false_count: 3,
                        annotated: false,
                        true_folded: false,
                        false_folded: false
                    }]
                ),
                (
                    5,
                    6,
                    vec![BranchCounts {
                        true_count: 5,
                        false_count: 0,
                        annotated: false,
                        true_folded: false,
                        false_folded: false
                    }]
                ),
            ]
        );
    }

    #[test]
    fn non_branch_regions_produce_no_spans() {
        let regions = vec![range(1, None, true)];
        assert_eq!(branch_spans_for_line("a && b", &regions).len(), 0);
    }

    #[test]
    fn line_segments_carves_out_branch_operands_from_tested_run() {
        let line = "a && b";
        let regions = vec![
            range(1, None, true),           // whole line, tested (Code region)
            branch_range(1, Some(2), 5, 3), // `a`
            branch_range(6, Some(7), 5, 0), // `b`
        ];
        let segments = line_segments(line, Some(&regions));
        assert_eq!(
            segments,
            vec![
                LineSegment::Branch {
                    loc: loc(1, Some(2)),
                    content: vec![LineSegment::Text("a".to_string(), Highlight::Tested)],
                    counts: vec![BranchCounts {
                        true_count: 5,
                        false_count: 3,
                        annotated: false,
                        true_folded: false,
                        false_folded: false
                    }],
                },
                LineSegment::Text("&& ".to_string(), Highlight::Tested),
                LineSegment::Branch {
                    loc: loc(6, Some(7)),
                    content: vec![LineSegment::Text("b".to_string(), Highlight::Tested)],
                    counts: vec![BranchCounts {
                        true_count: 5,
                        false_count: 0,
                        annotated: false,
                        true_folded: false,
                        false_folded: false
                    }],
                },
            ]
        );
    }

    #[test]
    fn text_outside_code_regions_is_not_highlighted() {
        // Regions rustc emits for the code below:
        // * the pattern only has a `Branch` region
        // * `Code` regions cover `x` and the two calls to `black_box`.
        let line = "    if let Some(_) = x { black_box(true) } else { black_box(false) }";
        let regions = vec![
            branch_range(12, Some(19), 0, 1), // `Some(_)`
            range(22, Some(23), true),        // `x`
            range(26, Some(35), false),       // `black_box`
            range(51, Some(60), true),        // `black_box`
        ];
        let html = render_line("outside-code", line, regions, LineCoverageStatus::Untested);
        assert!(html.contains(r#"<span class="branch-text">Some(_)</span>"#), "{html}");
        assert!(html.contains(r#"<span class="region-untested">black_box</span>"#), "{html}");
        assert_eq!(html.matches("region-untested").count(), 1, "{html}");
    }

    #[test]
    fn line_segments_without_regions_is_one_untested_text_run() {
        let line = "    baz();";
        assert_eq!(
            line_segments(line, None),
            vec![LineSegment::Text(line.to_string(), Highlight::Untested)]
        );
    }

    #[test]
    fn generate_function_shows_branch_marker_on_fully_tested_line() {
        let dir = std::env::temp_dir().join(format!("blanket-test-branch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let relative_path = std::path::PathBuf::from("lib.rs");
        std::fs::write(
            dir.join(&relative_path),
            r"
fn f(cond: bool) -> bool {
    cond && other()
}
"
            .trim(),
        )
        .unwrap();

        let mut regions = std::collections::BTreeMap::new();
        regions.insert(
            2,
            vec![
                range(1, None, true),           // whole line, tested
                branch_range(5, Some(9), 3, 0), // `cond`, true arm hit, false arm never hit
            ],
        );

        let lines = crate::LineCoverage {
            lines: vec![
                (1, LineCoverageStatus::Ignored),
                (2, LineCoverageStatus::Tested),
                (3, LineCoverageStatus::Ignored),
            ],
        };
        let function = FunctionCoverage::new(
            "f".to_string(),
            relative_path,
            lines,
            regions,
            Annotated::Not,
            BranchCoverage::default(),
        );

        let html = generate_function(&function, &dir).unwrap().into_string();
        std::fs::remove_dir_all(&dir).ok();

        assert!(
            html.contains(r#"<span class="branch-marker-true tested" title="true: 3"></span>"#)
        );
        assert!(
            html.contains(r#"<span class="branch-marker-false untested" title="false: 0"></span>"#)
        );
        // The branch's own text is rendered inside the `branch-group`,
        // followed by its marker with no gap, and exactly one space afterwards
        // before the next token (`&&` is HTML-escaped to `&amp;&amp;`). The T/F letters
        // themselves are drawn by CSS `::before` content, not real text, so a user copying
        // this line's text never picks them up.
        assert!(html.contains(r#"<span class="branch-text">cond</span>"#));
        assert!(html.contains("</span></span> &amp;&amp;"));
    }

    /// Renders `line` as the only line of a function.
    fn render_line(
        test_name: &str,
        line: &str,
        regions: Vec<ColumnRange>,
        status: LineCoverageStatus,
    ) -> String {
        let dir =
            std::env::temp_dir().join(format!("blanket-test-{test_name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let relative_path = std::path::PathBuf::from("lib.rs");
        std::fs::write(dir.join(&relative_path), line).unwrap();

        let function = FunctionCoverage::new(
            "f".to_string(),
            relative_path,
            crate::LineCoverage { lines: vec![(1, status)] },
            std::collections::BTreeMap::from([(1, regions)]),
            Annotated::Not,
            BranchCoverage::default(),
        );
        let html = generate_function(&function, &dir).unwrap().into_string();
        std::fs::remove_dir_all(&dir).ok();
        html
    }

    #[test]
    fn nested_branches_all_get_markers() {
        let line = "id(a && b) && c";
        for (name, status) in [
            ("nested-tested", LineCoverageStatus::Tested),
            ("nested-untested", LineCoverageStatus::Untested),
        ] {
            let regions = vec![
                range(1, None, true),
                branch_range(1, Some(11), 1, 2),  // `id(a && b)`
                branch_range(4, Some(5), 3, 4),   // `a`
                branch_range(9, Some(10), 5, 0),  // `b`
                branch_range(15, Some(16), 7, 8), // `c`
            ];
            let html = render_line(name, line, regions, status);

            let trues: Vec<_> = html.split("title=\"true: ").skip(1).map(|s| &s[..1]).collect();
            let falses: Vec<_> = html.split("title=\"false: ").skip(1).map(|s| &s[..1]).collect();
            // An outer branch's marker comes after the markers of the branches inside it.
            assert_eq!(trues, ["3", "5", "1", "7"], "{name}");
            assert_eq!(falses, ["4", "0", "2", "8"], "{name}");
        }
    }

    #[test]
    fn every_branch_with_the_same_span_gets_a_marker() {
        // `twice!(flag)` for `macro_rules! twice { ($c:expr) => { if $c {..} + if $c {..} } }`
        // gives two branches with the span of `flag`.
        let mut range = branch_range(8, Some(12), 1, 0);
        range.regions.push(RegionInfo { true_count: 0, false_count: Some(1), ..range.regions[0] });
        let html =
            render_line("same-span", "twice!(flag)", vec![range], LineCoverageStatus::Tested);
        assert_eq!(html.matches(r#"class="branch-group""#).count(), 1);
        assert_eq!(html.matches(r#"class="branch-marker""#).count(), 2);
        for title in ["true: 1", "false: 0", "true: 0", "false: 1"] {
            assert!(html.contains(&format!(r#"title="{title}""#)), "{title}");
        }
    }

    #[test]
    fn multiline_branch_gets_its_marker_only_on_the_last_line() {
        // `id(..)` spans all three lines.
        let source = r"
id(
    a
) && c
"
        .trim();
        let lines: Vec<_> = source.lines().collect();

        for (name, status) in [
            ("multiline-tested", || LineCoverageStatus::Tested),
            ("multiline-untested", || LineCoverageStatus::Untested),
        ] as [(&str, fn() -> LineCoverageStatus); 2]
        {
            let html = render_line(name, lines[0], vec![branch_range(1, None, 1, 2)], status());
            assert!(!html.contains(r#"class="branch-marker""#), "{name}");

            let regions = vec![branch_range(1, None, 1, 2), branch_range(5, Some(6), 3, 4)];
            let html = render_line(name, lines[1], regions, status());
            assert_eq!(html.matches(r#"class="branch-marker""#).count(), 1, "{name}");
            assert!(html.contains(r#"title="true: 3""#), "{name}");

            let regions = vec![branch_range(1, Some(2), 1, 2), branch_range(6, Some(7), 5, 6)];
            let html = render_line(name, lines[2], regions, status());
            assert_eq!(html.matches(r#"class="branch-marker""#).count(), 2, "{name}");
            assert!(html.contains(r#"title="true: 1""#), "{name}");
            assert!(html.contains(r#"title="true: 5""#), "{name}");
        }
    }

    #[test]
    fn all_parts_of_a_multiline_branch_share_an_id() {
        let source = r"
id(id(
    a
)) && c
"
        .trim();
        let locations = [
            (1, 1, 3, 3), // `id(id(a))`
            (1, 4, 3, 2), // `id(a)`
            (3, 7, 3, 8), // `c`
        ]
        .map(|(line_start, column_start, line_end, column_end)| {
            llvm_profparser::SourceLocation { line_start, column_start, line_end, column_end }
        });
        let info = RegionInfo {
            kind: RegionKind::Branch,
            true_count: 1,
            false_count: Some(1),
            true_folded: false,
            false_folded: false,
        };
        let infos: std::collections::BTreeMap<_, _> =
            locations.iter().map(|loc| (loc.clone(), vec![info])).collect();

        let mut ids = vec![];
        for (i, line) in source.lines().enumerate() {
            let regions = crate::column_ranges_for_line(&infos, i + 1, &[]);
            let html = render_line("multiline-id", line, regions, LineCoverageStatus::Tested);
            ids.push(
                html.split("data-branch=\"")
                    .skip(1)
                    .map(|s| s.split('"').next().unwrap().to_string())
                    .collect::<Vec<_>>(),
            );
        }

        let (outer, inner, c) = ("1:1-3:3", "1:4-3:2", "3:7-3:8");
        assert_eq!(ids, [vec![outer, inner], vec![outer, inner], vec![outer, inner, c]]);
    }

    #[test]
    fn partially_overlapping_branches_are_split() {
        let text = |text: &str| LineSegment::Text(text.to_string(), Highlight::Tested);
        let branch = |loc, counts: Option<(i64, i64)>, content| LineSegment::Branch {
            loc,
            content,
            counts: counts
                .into_iter()
                .map(|(true_count, false_count)| BranchCounts {
                    true_count,
                    false_count,
                    annotated: false,
                    true_folded: false,
                    false_folded: false,
                })
                .collect(),
        };

        // `a && b` and `b && c`, on a line whose code ran.
        let regions = vec![
            range(1, None, true),
            branch_range(1, Some(7), 1, 2),
            branch_range(6, Some(12), 3, 4),
        ];
        let (first, second) = (loc(1, Some(7)), loc(6, Some(12)));
        assert_eq!(
            line_segments("a && b && c", Some(&regions)),
            vec![
                branch(
                    first.clone(),
                    Some((1, 2)),
                    vec![text("a && "), branch(second.clone(), None, vec![text("b")])]
                ),
                branch(second, Some((3, 4)), vec![text("&& c")]),
            ]
        );

        // `a && b` and `b)`: the second branch is inside of a different pair of nested branches.
        let regions = vec![
            range(1, None, true),
            branch_range(1, Some(9), 1, 2),  // `(a && b)`
            branch_range(2, Some(8), 3, 4),  // `a && b`
            branch_range(7, Some(14), 5, 6), // `b) && c`
        ];
        let (outer, inner, third) = (loc(1, Some(9)), loc(2, Some(8)), loc(7, Some(14)));
        assert_eq!(
            line_segments("(a && b) && c", Some(&regions)),
            vec![
                branch(
                    outer,
                    Some((1, 2)),
                    vec![
                        text("("),
                        branch(
                            inner,
                            Some((3, 4)),
                            vec![text("a && "), branch(third.clone(), None, vec![text("b")])]
                        ),
                        branch(third.clone(), None, vec![text(")")]),
                    ]
                ),
                branch(third, Some((5, 6)), vec![text("&& c")]),
            ]
        );
    }

    #[test]
    fn split_branch_keeps_its_counts_if_only_whitespace_is_left() {
        let regions = vec![branch_range(1, Some(7), 1, 2), branch_range(6, Some(8), 3, 4)];
        let html = render_line("split-space", "a && b  ", regions, LineCoverageStatus::Tested);
        assert_eq!(html.matches(r#"title="true: 3""#).count(), 1);
    }

    /// Generates a report with a single one-line function.
    fn report(
        test_name: &str,
        status: LineCoverageStatus,
        branches: BranchCoverage,
    ) -> Result<String, String> {
        let dir =
            std::env::temp_dir().join(format!("blanket-test-{test_name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("lib.rs"), "fn f() {}").unwrap();

        let function = FunctionCoverage::new(
            "f".to_string(),
            "lib.rs".into(),
            crate::LineCoverage { lines: vec![(1, status)] },
            std::collections::BTreeMap::new(),
            Annotated::Not,
            branches,
        );
        let result = generate(&[function], &dir);
        std::fs::remove_dir_all(&dir).ok();
        result.map(|html| html.into_string()).map_err(|error| error.to_string())
    }

    #[test]
    fn report_without_lines_is_an_error() {
        let branches = BranchCoverage { tested: 1, untested: 0, annotated: 0 };
        let error =
            report("no-lines", LineCoverageStatus::Ignored, branches).map(drop).unwrap_err();
        assert!(error.contains("no lines"), "{error}");
    }

    #[test]
    fn report_without_branches_shows_branch_coverage_as_not_applicable() {
        let branches = BranchCoverage::default();
        let html = report("no-branches", LineCoverageStatus::Tested, branches).unwrap();
        assert!(html.contains("n/a (0/0 branches)"), "{html}");
        assert!(html.contains("100.00% (1/1 lines)"));
    }

    #[test]
    fn incomplete_coverage_is_not_rounded_up_to_100_percent() {
        let branches = BranchCoverage { tested: 99_999, untested: 1, annotated: 0 };
        let html = report("rounding", LineCoverageStatus::Tested, branches).unwrap();
        assert!(html.contains("99.99% (99999/100000 branches)"));
        assert!(html.contains("100.00% (1/1 lines)"));
    }

    #[test]
    fn annotated_branch_arms_are_not_shown_as_missed() {
        for (name, status) in [
            ("annotated-tested", LineCoverageStatus::Tested),
            ("annotated-untested", LineCoverageStatus::Untested),
            ("annotated-annotated", LineCoverageStatus::Annotated),
            ("annotated-ignored", LineCoverageStatus::Ignored),
        ] {
            let mut branch = branch_range(4, Some(10), 0, 2);
            branch.annotated = true;
            let html = render_line(name, "if a == 1 {", vec![branch], status);
            assert!(html.contains(r#"class="branch-marker-true annotated""#), "{name}");
            // Only missed arms need an annotation.
            assert!(html.contains(r#"class="branch-marker-false tested""#), "{name}");
        }
    }

    #[test]
    fn folded_branch_arm_is_marked_as_folded() {
        let mut branch = branch_range(10, Some(15), 0, 2);
        branch.regions[0].true_folded = true;
        let html =
            render_line("folded", "input && false", vec![branch], LineCoverageStatus::Tested);
        assert!(
            html.contains(r#"<span class="branch-marker-true folded" title="true: folded">"#),
            "{html}"
        );
        assert!(html.contains(r#"<span class="branch-marker-false tested" title="false: 2">"#));
    }

    #[test]
    fn branches_on_ignored_lines_get_markers() {
        let line = "if let Some(_) =";
        let regions = vec![branch_range(8, Some(15), 1, 2)];
        let html = render_line("ignored-branch", line, regions, LineCoverageStatus::Ignored);
        assert_eq!(html.matches(r#"class="branch-marker""#).count(), 1);
        assert!(html.contains(r#"<span class="branch-text">Some(_)</span>"#));
    }
}
