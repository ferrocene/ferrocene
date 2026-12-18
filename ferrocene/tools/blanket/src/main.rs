// Derived from https://github.com/xd009642/llvm-profparser/blob/f12a20d33b371f62a3b63f3a19d2320c25aa48b9/src/bin/cov.rs

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

#[allow(unused_imports)]
use anyhow::{Context as _, Result};
use build_helper::symbol_report::AnnotationSpan;
use clap::{Parser, Subcommand};
use llvm_profparser::instrumentation_profile::types::InstrumentationProfile;
use llvm_profparser::*;
use maud::Render;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::{Layer, Registry};

mod html_report;
mod rustc_driver;

#[derive(Clone, Debug, Eq, PartialEq, Parser)]
pub struct Opts {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Clone, Debug, Eq, PartialEq, Subcommand)]
pub enum Command {
    Show {
        #[command(flatten)]
        show: ShowCommand,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Parser)]
pub struct ShowCommand {
    /// File with the profile data obtained after an instrumented run. This differs from llvm-cov
    /// in that if multiple profiles are given it will do the equivalent of a llvm-profdata merge
    /// on them.
    #[arg(long = "instr-profile", short = 'p')]
    instr_profile: Vec<PathBuf>,
    /// Coverage executable or object file
    #[arg(long = "object", short = 'o')]
    objects: Vec<PathBuf>,
    /// Pair of paths for a remapping to allow loading files after move. Comma separated in the
    /// order `source,dest`
    #[arg(long = "path-equivalence")]
    path_remapping: Option<String>,
    // #[structopt(long = "rustdoc-json", short = "j")]
    // rustdoc_json: PathBuf,
    #[arg(long = "report", short = 'r')]
    symbol_report: PathBuf,
    #[arg(long = "ferrocene-src", short = 's')]
    ferrocene: PathBuf,
    /// Turn on debug logging
    #[arg(long)]
    debug: bool,
    /// Produce a HTML report
    #[arg(long)]
    html_out: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
enum LineCoverageStatus {
    Tested,
    Untested,
    Annotated,
    Ignored,
}

impl fmt::Display for LineCoverageStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LineCoverageStatus::Tested => write!(f, "Tested"),
            LineCoverageStatus::Untested => write!(f, "Untested"),
            LineCoverageStatus::Annotated => write!(f, "Annotated"),
            LineCoverageStatus::Ignored => write!(f, "Ignored"),
        }
    }
}

#[derive(Debug)]
struct LineCoverage {
    lines: Vec<(usize, LineCoverageStatus)>,
}

#[derive(Debug, Clone)]
struct ColumnRange {
    /// 1-based byte column of the first byte in the region.
    start_col: usize,
    /// 1-based byte column just past the last byte in the region.
    /// `None` means the region continues past the end of this line.
    end_col: Option<usize>,
    tested: bool,
    /// Where the whole region is, including the parts of it that are on other lines.
    loc: SourceLocation,
    /// Whether the region is inside the code of an annotation.
    annotated: bool,
    /// Every individual region covering this exact span. There can be more than one: e.g. a
    /// `Branch` region and the `MCDCDecision` region it's part of commonly share the same source
    /// span, and each has its own independent counter(s).
    regions: Vec<RegionInfo>,
}

impl ColumnRange {
    /// Whether this is a range of code, and not only of a branch.
    ///
    /// Only `Code` regions affect line coverage.  For example:
    ///
    /// ```rust ignore
    /// if let Some(_) = v { // note the `_`
    /// ```
    /// has both `Code` region for `v` and `Branch` region for `Some( ... )`
    /// and `None`. If there's a test that only runs for `None` then
    /// branch coverage will show red `T` but the line itself should be green.
    ///
    /// Note that a similar line
    /// ```rust ignore
    /// if let Some(x) = v { // note the `x`
    /// ```
    /// with only a `None` test would have two code regions: one for `v`
    /// and a new one for `x`.
    /// `x` region will have a count of 0 and highlighted in red.
    fn is_code(&self) -> bool {
        // If we don't know anything about the range assume that it's code.
        self.regions.is_empty() || self.regions.iter().any(|info| info.kind == RegionKind::Code)
    }
}

#[derive(Debug, Clone, Copy)]
struct RegionInfo {
    kind: RegionKind,
    true_count: i64,
    /// Only meaningful for `RegionKind::Branch` and `RegionKind::MCDCBranch`.
    false_count: Option<i64>,
    /// The compiler proved that this branch arm can't be taken, so there is no counter for it.
    true_folded: bool,
    /// Like `true_folded`, but for the false arm.
    false_folded: bool,
}

impl RegionInfo {
    fn is_branch(&self) -> bool {
        matches!(self.kind, RegionKind::Branch | RegionKind::MCDCBranch)
    }

    /// Hit counts of the branch arms that can be tested, i.e. the ones that aren't folded.
    ///
    /// For example, in `input && false` the literal can never be true, so only its false arm
    /// counts. This follows `llvm-cov`, which leaves folded arms out of its branch totals.
    fn measurable_arms(&self) -> impl Iterator<Item = i64> {
        [(self.true_count, self.true_folded), (self.false_count.unwrap_or(0), self.false_folded)]
            .into_iter()
            .filter(|&(_, folded)| !folded)
            .map(|(count, _)| count)
    }
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum FunctionCoverageStatus {
    FullyTested,
    PartiallyTested,
    FullyUntested,
    FullyIgnored,
}

impl FunctionCoverageStatus {
    fn new(lines: &LineCoverage, branches: &BranchCoverage) -> Self {
        let line_coverage_status = match lines {
            // If all lines are ignored, the function is ignored.
            lines
                if lines.lines.iter().all(|(_, status)| *status == LineCoverageStatus::Ignored) =>
            {
                FunctionCoverageStatus::FullyIgnored
            }
            // If at least one line is covered and all other lines are either covered or ignored, the function is fully tested.
            lines
                if lines.lines.iter().all(|(_, status)| {
                    *status == LineCoverageStatus::Ignored || *status == LineCoverageStatus::Tested
                }) =>
            {
                FunctionCoverageStatus::FullyTested
            }
            // If at least one line is uncovered and all other lines are uncovered or ignored, the function is fully untested
            lines
                if lines.lines.iter().all(|(_, status)| {
                    *status == LineCoverageStatus::Untested
                        || *status == LineCoverageStatus::Annotated
                        || *status == LineCoverageStatus::Ignored
                }) =>
            {
                FunctionCoverageStatus::FullyUntested
            }
            // Otherwise, the function mixes uncovered and covered lines.
            _ => FunctionCoverageStatus::PartiallyTested,
        };

        // A function with all lines covered can still have uncovered branches.
        // For example, all lines of
        //
        // ```ignore
        // fn maybe_add(mut x: u32) -> u32 {
        //     if x > 0 {
        //         x += 1
        //     }
        //     x
        // }
        //
        // #[test]
        // fn test_maybe_add() {
        //     assert_eq!(maybe_add(1), 2)
        // }
        // ```
        //
        // are covered, even though the case when `x = 0` is not tested.
        //
        // We also look for annotated branches.
        if line_coverage_status == FunctionCoverageStatus::FullyTested
            && branches.untested + branches.annotated > 0
        {
            FunctionCoverageStatus::PartiallyTested
        } else {
            line_coverage_status
        }
    }

    fn to_css_class(&self) -> &str {
        match self {
            FunctionCoverageStatus::FullyTested => "fully-tested",
            FunctionCoverageStatus::PartiallyTested => "partially-tested",
            FunctionCoverageStatus::FullyUntested => "fully-untested",
            FunctionCoverageStatus::FullyIgnored => "fully-ignored",
        }
    }

    fn to_human(&self) -> &str {
        match self {
            FunctionCoverageStatus::FullyTested => "Fully Tested",
            FunctionCoverageStatus::PartiallyTested => "Partially Tested",
            FunctionCoverageStatus::FullyUntested => "Fully Untested",
            FunctionCoverageStatus::FullyIgnored => "Fully Ignored",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Annotated {
    Fully,
    Partially,
    Not,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct BranchCoverage {
    tested: usize,
    untested: usize,
    annotated: usize,
}

#[derive(Debug)]
struct FunctionCoverage {
    source_name: String,
    relative_path: PathBuf,
    lines: LineCoverage,
    regions: BTreeMap<usize, Vec<ColumnRange>>,
    status: FunctionCoverageStatus,
    annotated: Annotated,
    branches: BranchCoverage,
}

impl FunctionCoverage {
    fn new(
        source_name: String,
        filename: PathBuf,
        lines: LineCoverage,
        regions: BTreeMap<usize, Vec<ColumnRange>>,
        annotated: Annotated,
        branches: BranchCoverage,
    ) -> Self {
        let status = FunctionCoverageStatus::new(&lines, &branches);
        Self { source_name, relative_path: filename, lines, regions, status, annotated, branches }
    }
}

/// Counts the branch arms of a function (true/false, counted separately), split
/// into `(tested, untested, annotated)`.
/// An untested arm counts as `annotated` instead of `untested` when the branch
/// is inside the code of an annotation. Folded arms aren't counted at all.
///
/// `file_region_infos` must only have the function's own regions. They are all counted, even the
/// ones outside the function's lines: a branch from a macro can start in the macro's definition.
fn count_branches(
    file_region_infos: &BTreeMap<SourceLocation, Vec<RegionInfo>>,
    annotations: &mut [Annotation],
) -> BranchCoverage {
    let mut branches = BranchCoverage::default();
    for (loc, infos) in file_region_infos {
        for info in infos {
            if info.is_branch() {
                for count in info.measurable_arms() {
                    // In a function where you hit `panic!` before a condition
                    // the initial counters for `Branch` region may be `-1`,
                    // so a tested arm must have a positive count.
                    if count > 0 {
                        branches.tested += 1;
                    } else if use_annotation(annotations, |annotation| annotation.contains(loc)) {
                        branches.annotated += 1;
                    } else {
                        branches.untested += 1;
                    }
                }
            }
        }
    }
    branches
}

struct Span {
    filename: PathBuf,
    start_line: usize,
    end_line: usize,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Annotation {
    /// The code that the annotation applies to.
    span: AnnotationSpan,
    unused: bool,
}

impl Annotation {
    /// Whether the region is inside the code that the annotation applies to.
    ///
    /// Only the code itself counts, not the whole lines it's on: in `#[annotation] f(); a && b`,
    /// the annotation applies to `f()`, and not to `a && b`.
    fn contains(&self, loc: &SourceLocation) -> bool {
        let AnnotationSpan { start_line, start_col, end_line, end_col } = self.span;
        (start_line, start_col) <= (loc.line_start, loc.column_start)
            && (loc.line_end, loc.column_end) <= (end_line, end_col)
    }

    /// Whether the line has any of the code that the annotation applies to.
    fn contains_line(&self, line: usize) -> bool {
        (self.span.start_line..=self.span.end_line).contains(&line)
    }
}

/// Checks if there's an annotation that `applies`, and marks it as used.
///
/// Only call this for code that is not tested, otherwise we won't notice unused annotations.
fn use_annotation(annotations: &mut [Annotation], applies: impl Fn(&Annotation) -> bool) -> bool {
    let annotation = annotations.iter_mut().find(|annotation| applies(annotation));
    match annotation {
        Some(annotation) => {
            annotation.unused = false;
            true
        }
        None => false,
    }
}

/// Marks lines of a function that wasn't compiled for the profile as annotated, if an annotation
/// has code on them. Without coverage regions there are no columns to compare.
fn annotate_uninstrumented_lines(
    annotations: &mut [Annotation],
    lines: &mut [(usize, LineCoverageStatus)],
) {
    for (line, status) in lines {
        if *status == LineCoverageStatus::Untested
            && use_annotation(annotations, |annotation| annotation.contains_line(*line))
        {
            *status = LineCoverageStatus::Annotated;
        }
    }
}

/// Marks an untested line as annotated if all of its untested code is inside annotations.
fn annotate_line(
    annotations: &mut [Annotation],
    status: LineCoverageStatus,
    ranges: &[ColumnRange],
) -> LineCoverageStatus {
    if status != LineCoverageStatus::Untested {
        return status;
    }
    let mut untested = ranges.iter().filter(|range| range.is_code() && !range.tested).peekable();
    if untested.peek().is_none() {
        return status;
    }
    let mut all_annotated = true;
    for range in untested {
        // Annotations of a part of the line are used, even if the line stays untested.
        all_annotated &= use_annotation(annotations, |annotation| annotation.contains(&range.loc));
    }
    if all_annotated { LineCoverageStatus::Annotated } else { status }
}

fn get_annotation_status(
    lines: &[(usize, LineCoverageStatus)],
    branches: &BranchCoverage,
) -> Annotated {
    let count_lines = |expected| lines.iter().filter(|(_, status)| *status == expected).count();
    let annotated = count_lines(LineCoverageStatus::Annotated) + branches.annotated;
    let untested = count_lines(LineCoverageStatus::Untested) + branches.untested;

    if annotated == 0 {
        // If no lines or branches are annotated, the function is not annotated.
        Annotated::Not
    } else if untested > 0 {
        // If some lines or branches are neither tested nor annotated, the function is partially
        // annotated.
        Annotated::Partially
    } else {
        // Otherwise the function is fully annotated
        Annotated::Fully
    }
}

fn absolute_source_path(ferrocene: &Path, filename: &Path) -> Result<PathBuf> {
    if filename.is_relative() {
        ferrocene
            .join(filename)
            .canonicalize()
            .context(format!("failed to canonicalize {filename:?}"))
    } else {
        Err(anyhow::anyhow!("Absolute paths are forbidden, they break reproducability."))
    }
}

/// Regions by file and location. See [`regions_by_location`] for which regions of different
/// function records are merged into one.
type RegionsByLocation = BTreeMap<PathBuf, BTreeMap<SourceLocation, Vec<RegionInfo>>>;

/// Computes the coverage of one function from the regions of its own function records.
///
/// `profiled_files` are the files that have regions of any function. If the function's file
/// isn't one of them, nothing in the file was compiled for the profile, so every line is untested.
fn get_coverage(
    span: Span,
    ferrocene: &std::path::Path,
    source_name: String,
    annotations: Option<&mut Vec<Annotation>>,
    profiled_files: &HashSet<&Path>,
    own_region_infos: &RegionsByLocation,
) -> Result<FunctionCoverage> {
    let Span { filename, start_line, end_line } = span;
    let annotations = annotations.map_or(&mut [][..], |annotations| annotations.as_mut_slice());
    let absolute_path = absolute_source_path(ferrocene, &filename)?;

    let source_lines = start_line..=end_line;

    // we didn't get any hits from the tool, so we don't know which lines shouldn't be
    // considered. report them all as considered and missing coverage.
    if !profiled_files.contains(absolute_path.as_path()) {
        let mut no_coverage = LineCoverage {
            lines: source_lines.clone().map(|i| (i, LineCoverageStatus::Untested)).collect(),
        };
        println!(
            "warning: couldn't find source file {} in coverage report",
            absolute_path.display()
        );

        // All lines require annotations as we didn't get any hits from the tool.
        annotate_uninstrumented_lines(annotations, &mut no_coverage.lines);
        let branches = BranchCoverage::default();
        let annotated = get_annotation_status(&no_coverage.lines, &branches);

        return Ok(FunctionCoverage::new(
            source_name,
            filename,
            no_coverage,
            BTreeMap::new(),
            annotated,
            branches,
        ));
    }

    let empty = BTreeMap::new();
    let file_region_infos = own_region_infos.get(&absolute_path).unwrap_or(&empty);
    if file_region_infos.is_empty() {
        println!(
            "warning: no coverage records for {source_name} in {}, so all of its lines are ignored",
            filename.display()
        );
    }

    let mut covered = vec![];
    let mut regions = BTreeMap::new();
    for line in source_lines.clone() {
        // one more thing to do: within a function, some lines will always be uncovered (e.g. }
        // closing braces). so we do have to trust the coverage tool to report those accurately.
        let line_regions = column_ranges_for_line(file_region_infos, line, annotations);
        let mut code_regions = line_regions.iter().filter(|range| range.is_code()).peekable();
        let status = if code_regions.peek().is_none() {
            LineCoverageStatus::Ignored
        } else if code_regions.all(|range| range.tested) {
            LineCoverageStatus::Tested
        } else {
            LineCoverageStatus::Untested
        };
        let status = annotate_line(annotations, status, &line_regions);
        // Keep every region covering this line (not just untested ones) so the report can show
        // what regions cover a given line, regardless of its overall status.
        if !line_regions.is_empty() {
            regions.insert(line, line_regions);
        }
        covered.push((line, status));
    }

    let branches = count_branches(file_region_infos, annotations);
    // The report draws the counts of a branch on the line where it ends.
    let hidden = file_region_infos
        .iter()
        .filter(|(loc, infos)| {
            !source_lines.contains(&loc.line_end) && infos.iter().any(RegionInfo::is_branch)
        })
        .count();
    if hidden > 0 {
        println!(
            "warning: {hidden} branch location(s) of {source_name} end outside of its lines \
            {start_line}-{end_line} in {}, so the report counts them without showing them",
            filename.display()
        );
    }
    let annotated = get_annotation_status(&covered, &branches);

    Ok(FunctionCoverage::new(
        source_name,
        filename,
        LineCoverage { lines: covered },
        regions,
        annotated,
        branches,
    ))
}

// Ported from the private `CoverageMapping::get_simple_counters` in `llvm_profparser`.
fn simple_counters(
    profile: &InstrumentationProfile,
    func: &FunctionRecordV3,
) -> HashMap<Counter, i64> {
    let mut result = HashMap::new();
    result.insert(Counter::default(), 0);
    if let Some(func_record) = profile.find_record_by_hash(func.header.name_hash) {
        for (id, count) in func_record.record.counts.iter().enumerate() {
            result.insert(Counter::instrumentation(id as u64), *count as i64);
        }
    }
    result
}

// Ported from the resolution loop inside `CoverageMapping::generate_subreport` in `llvm_profparser`,
// because the public `CoverageReport.hits` only shows hits for `true` branch
// for `Branch` regions. `false` branch count is lost in public API.
fn resolve_all_counters(
    profile: &InstrumentationProfile,
    func: &FunctionRecordV3,
) -> HashMap<Counter, i64> {
    let mut region_ids = simple_counters(profile, func);

    let mut pending_exprs = vec![];
    for (expr_index, expr) in func.expressions.iter().enumerate().rev() {
        let lhs = region_ids.get(&expr.lhs).copied();
        let rhs = region_ids.get(&expr.rhs).copied();
        match (lhs, rhs) {
            (Some(lhs), Some(rhs)) => {
                let count = match expr.kind {
                    ExprKind::Subtract => lhs.saturating_sub(rhs),
                    ExprKind::Add => lhs.saturating_add(rhs),
                };
                region_ids.insert(
                    Counter { kind: CounterType::Expression(expr.kind), id: expr_index as u64 },
                    count,
                );
            }
            _ => {
                // These counters were optimised out, so just add them in as 0.
                if lhs.is_none() && expr.lhs.is_instrumentation() {
                    region_ids.insert(expr.lhs, 0);
                }
                if rhs.is_none() && expr.rhs.is_instrumentation() {
                    region_ids.insert(expr.rhs, 0);
                }
                pending_exprs.push(Some((expr_index, expr)));
            }
        }
    }

    // ``rev()` doesn't guarantee a dependency-respecting order`.
    // So expressions can depend on other expressions that haven't been
    // resolved yet.
    // Retry the unresolved ones until none are left or we run out of attempts.
    let mut index = 0;
    let mut cleared_expressions = 0;
    let mut tries_left = pending_exprs.len() + 1;
    while pending_exprs.len() != cleared_expressions {
        assert!(tries_left > 0, "could not resolve all counter expressions for {func:?}");
        if index >= pending_exprs.len() {
            index = 0;
            tries_left -= 1;
        }
        let Some((expr_index, expr)) = pending_exprs[index] else {
            index += 1;
            continue;
        };
        let lhs = region_ids.get(&expr.lhs).copied();
        let rhs = region_ids.get(&expr.rhs).copied();
        match (lhs, rhs) {
            (Some(lhs), Some(rhs)) => {
                let count = match expr.kind {
                    ExprKind::Subtract => lhs - rhs,
                    ExprKind::Add => lhs + rhs,
                };
                region_ids.insert(
                    Counter { kind: CounterType::Expression(expr.kind), id: expr_index as u64 },
                    count,
                );
                pending_exprs[index] = None;
                cleared_expressions += 1;
            }
            _ => index += 1,
        }
    }

    region_ids
}

fn region_info(region: &CounterMappingRegion, resolved: &HashMap<Counter, i64>) -> RegionInfo {
    let true_count = resolved.get(&region.count).copied().unwrap_or_default();
    let is_branch = matches!(region.kind, RegionKind::Branch | RegionKind::MCDCBranch);
    let false_count =
        is_branch.then(|| resolved.get(&region.false_count).copied().unwrap_or_default());
    // A branch arm without a counter is one that the compiler proved impossible.
    RegionInfo {
        kind: region.kind,
        true_count,
        false_count,
        true_folded: is_branch && region.count.is_zero(),
        false_folded: is_branch && region.false_count.is_zero(),
    }
}

/// Coverage data of one compiled function: a monomorphic function, or one instance of a generic one.
#[derive(Debug, Clone)]
struct FunctionRecord {
    /// The function's name, without crate hashes: see [`normalize_name`]. Empty if the profile
    /// doesn't know the name, which is the case for generic functions that were never instantiated.
    name: String,
    regions: Vec<Region>,
}

#[derive(Debug, Clone)]
struct Region {
    path: PathBuf,
    loc: SourceLocation,
    info: RegionInfo,
}

/// Makes the mangled names of a function from separate compilations equal.
///
/// Mangled names contain hashes of crates, and those change between compilations. For example,
/// Cargo can link a library built for an earlier command into a test executable, while the symbol
/// report comes from a separate compilation. Demangling without the hashes keeps the rest of the
/// name intact, so different functions keep different names.
fn normalize_name(name: &str) -> String {
    match rustc_demangle::try_demangle(name) {
        Ok(demangled) => format!("{demangled:#}"),
        Err(_) => name.to_owned(),
    }
}

/// Function records of all object files, with each compiled function only once.
#[derive(Debug, Default)]
struct FunctionRecords {
    records: Vec<FunctionRecord>,
    /// Position in `records` by name hash, and whether that record is of a compiled function.
    by_name_hash: HashMap<u64, (usize, bool)>,
}

impl FunctionRecords {
    /// Adds a record unless it's for a function that was already added from another object file.
    ///
    /// Every executable that links a library contains records for its functions, while the profile
    /// has only one set of counters for each function, so adding all of them would count every
    /// hit once per executable. A zero `fn_hash` marks a placeholder that `rustc` emits for a
    /// function it didn't compile, so the record of the compiled function replaces it.
    fn insert(&mut self, name_hash: u64, fn_hash: u64, record: FunctionRecord) {
        let compiled = fn_hash != 0;
        match self.by_name_hash.get_mut(&name_hash) {
            Some((index, existing_compiled)) => {
                if compiled && !*existing_compiled {
                    self.records[*index] = record;
                    *existing_compiled = true;
                }
            }
            None => {
                self.by_name_hash.insert(name_hash, (self.records.len(), compiled));
                self.records.push(record);
            }
        }
    }
}

/// The regions of `records`, with the counts of the same region in different records added up.
///
/// Regions are the same if they have the same location and kind, and the same position among
/// the regions of that location and kind in their records. Positions matter because a macro can
/// put several regions at one location of the same function, e.g. a `tt` argument used twice
/// gives two separate branches with the same span:
///
/// ```rust ignore
/// macro_rules! twice { ($c:expr) => { if $c { 1 } else { 0 } + if $c { 1 } else { 0 } } }
/// ```
///
/// Instances of a generic function have their regions in the same order, so their counts are
/// added up position by position.
fn regions_by_location<'a>(
    records: impl IntoIterator<Item = &'a FunctionRecord>,
) -> RegionsByLocation {
    let mut region_infos = RegionsByLocation::new();
    for record in records {
        let mut seen: HashMap<(&Path, &SourceLocation, RegionKind), usize> = HashMap::new();
        for Region { path, loc, info } in &record.regions {
            let position = seen.entry((path, loc, info.kind)).or_default();
            let nth = *position;
            *position += 1;
            let by_loc =
                region_infos.entry(path.clone()).or_default().entry(loc.clone()).or_default();
            match by_loc.iter_mut().filter(|existing| existing.kind == info.kind).nth(nth) {
                Some(existing) => {
                    existing.true_count += info.true_count;
                    if let Some(fc) = info.false_count {
                        *existing.false_count.get_or_insert(0) += fc;
                    }
                    // An arm is only untestable if every copy of this region agrees.
                    existing.true_folded &= info.true_folded;
                    existing.false_folded &= info.false_folded;
                }
                None => by_loc.push(*info),
            }
        }
    }
    region_infos
}

/// Function data from the symbol report
#[derive(Debug, Clone, Copy)]
struct SymbolLocation<'a> {
    path: &'a Path,
    start_line: usize,
    end_line: usize,
    /// The normalized linkage name, or an empty string for generic functions.
    name: &'a str,
}

impl FunctionRecord {
    /// The file and lines of the function's code. The lines are based on `Code`
    /// regions only. A function body produced by a macro can have the borders
    /// of its `Branch` regions extend beyond function code all the way to
    /// macro definition, so they are unreliable for calculating the extent.
    ///
    /// Extent is useful for attributing `Branch` and `Code` regions of nested
    /// functions and closures to the outer function for computing coverage.
    /// Closures do not get their own dedicated items in symbol report.
    fn extent(&self) -> Option<(&Path, usize, usize)> {
        let path = &self.regions.first()?.path;
        let code = self
            .regions
            .iter()
            .filter(|region| region.path == *path && region.info.kind == RegionKind::Code);
        let first = code.clone().map(|region| region.loc.line_start).min()?;
        let last = code.map(|region| region.loc.line_end).max()?;
        Some((path, first, last))
    }
}

/// For each symbol, the positions in `records` of the function records that
/// belong to it.
///
/// * A record belongs to the symbols with its name.
/// * Closures aren't in the symbol report, so a closure belongs to the named
/// outer symbol (function) that defines it.
/// * Other records, such as instances of generic functions, belong to
/// the innermost symbol whose lines contain the record's code.
///
/// If several symbols have the same lines, for example functions from
/// the same `#[derive]`, they share the record.
fn assign_records(symbols: &[SymbolLocation<'_>], records: &[FunctionRecord]) -> Vec<Vec<usize>> {
    let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut by_path: HashMap<&Path, Vec<usize>> = HashMap::new();
    for (index, symbol) in symbols.iter().enumerate() {
        if !symbol.name.is_empty() {
            by_name.entry(symbol.name).or_default().push(index);
        }
        by_path.entry(symbol.path).or_default().push(index);
    }

    let mut assigned = vec![Vec::new(); symbols.len()];
    for (index, record) in records.iter().enumerate() {
        let owners = named_owners(&by_name, &record.name).or_else(|| {
            let (path, first, last) = record.extent()?;
            let around: Vec<usize> = by_path
                .get(path)?
                .iter()
                .copied()
                .filter(|&s| symbols[s].start_line <= first && last <= symbols[s].end_line)
                .collect();
            let size = |s: usize| symbols[s].end_line - symbols[s].start_line;
            let innermost = around.iter().map(|&s| size(s)).min()?;
            Some(around.into_iter().filter(|&s| size(s) == innermost).collect())
        });
        for owner in owners.into_iter().flatten() {
            assigned[owner].push(index);
        }
    }
    assigned
}

fn named_owners(by_name: &HashMap<&str, Vec<usize>>, mut name: &str) -> Option<Vec<usize>> {
    while !name.is_empty() {
        if let Some(owners) = by_name.get(name) {
            return Some(owners.clone());
        }
        // Closures are named like `f::{closure#0}`.
        name = name.strip_suffix('}')?.rsplit_once("::{")?.0;
    }
    None
}

// Ported from `CoverageReport::apply_remapping` in `llvm_profparser`.
fn remap_coverage_path(path: PathBuf, path_remapping: Option<&str>) -> PathBuf {
    let Some(path_remapping) = path_remapping else { return path };
    let Some((source, dest)) = path_remapping.split_once(',') else { return path };
    match path.strip_prefix(Path::new(source)) {
        Ok(rest) => Path::new(dest).join(rest),
        Err(_) => path,
    }
}

fn column_ranges_for_line(
    region_infos: &BTreeMap<SourceLocation, Vec<RegionInfo>>,
    line: usize,
    annotations: &[Annotation],
) -> Vec<ColumnRange> {
    let mut ranges: Vec<ColumnRange> = region_infos
        .iter()
        .filter(|(loc, _)| loc.line_start <= line && loc.line_end >= line)
        .map(|(loc, regions)| {
            let start_col = if loc.line_start == line { loc.column_start } else { 1 };
            let end_col = if loc.line_end == line { Some(loc.column_end) } else { None };
            // Code was executed if its `Code` region was. For a branch, the code
            // was executed if its true arm was taken.
            let mut code = regions.iter().filter(|info| info.kind == RegionKind::Code).peekable();
            let tested = if code.peek().is_some() {
                code.any(|info| info.true_count > 0)
            } else {
                regions.iter().any(|info| info.true_count > 0)
            };
            ColumnRange {
                start_col,
                end_col,
                tested,
                loc: loc.clone(),
                annotated: annotations.iter().any(|annotation| annotation.contains(loc)),
                regions: regions.clone(),
            }
        })
        .collect();
    ranges.sort_by_key(|range| range.start_col);
    ranges
}

impl ShowCommand {
    fn run(&self) -> Result<()> {
        if self.debug {
            let _ = enable_debug_logging();
        }
        let instr_prof = if self.instr_profile.len() == 1 {
            parse(&self.instr_profile[0])?
        } else if self.instr_profile.len() > 1 {
            merge_profiles(&self.instr_profile)?
        } else {
            panic!("Must provide an instrumentation profile");
        };
        let mapping = CoverageMapping::new(&self.objects, &instr_prof, false)?;
        if let Some(remapping) = &self.path_remapping {
            remapping
                .parse::<PathRemapping>()
                .map_err(|e| anyhow::anyhow!("invalid --path-equivalence value: {e:?}"))?;
        }

        let records = self.load_function_records(&instr_prof, mapping)?;

        let mut coverage = rustc_driver::coverage(self, self.path_remapping.as_deref(), &records)?;
        coverage.sort_by(|f1, f2| f1.source_name.cmp(&f2.source_name));
        let coverage = coverage;

        let total = coverage.len();
        let mut count_fully_tested = 0;
        let mut count_fully_annotated = 0;
        let mut count_partially_tested = 0;
        let mut count_fully_untested = 0;
        let mut count_fully_ignored = 0;
        for function in &coverage {
            match function.status {
                FunctionCoverageStatus::FullyTested => count_fully_tested += 1,
                FunctionCoverageStatus::FullyIgnored => count_fully_ignored += 1,
                _ if function.annotated == Annotated::Fully => count_fully_annotated += 1,
                FunctionCoverageStatus::PartiallyTested => count_partially_tested += 1,
                FunctionCoverageStatus::FullyUntested => count_fully_untested += 1,
            };
        }
        println!(
            "---\n\
            Fully Tested: {count_fully_tested}\n\
            Fully Annotated: {count_fully_annotated}\n\
            Partially tested: {count_partially_tested}\n\
            Fully untested: {count_fully_untested}\n\
            Fully ignored: {count_fully_ignored}\n\
            Total: {total}\n\
            ---"
        );

        if let Some(ref html_out) = self.html_out {
            let out = html_out.display();
            let html = html_report::generate(&coverage, &self.ferrocene)
                .context("failed to generate HTML report")?;
            let parent = html_out.parent().unwrap();
            std::fs::create_dir_all(parent)
                .context(format!("Failed to create {}", parent.display()))?;
            std::fs::write(html_out, html.render().into_string())
                .context(format!("failed to write HTML report to {out}"))?;
            println!("Generated coverage report at {out}");
        }

        Ok(())
    }

    fn load_function_records(
        &self,
        instr_prof: &InstrumentationProfile,
        mapping: CoverageMapping<'_>,
    ) -> Result<FunctionRecords> {
        let mut records = FunctionRecords::default();
        for info in mapping.mapping_info_iter() {
            let info = info?;
            for func in &info.cov_fun {
                let paths = info.get_files_from_id(func.header.filenames_ref);
                if paths.is_empty() {
                    continue;
                }
                let resolved = resolve_all_counters(instr_prof, func);
                let regions: Vec<Region> = func
                    .regions
                    .iter()
                    .filter_map(|region| {
                        let path = paths.get(region.file_id)?;
                        Some(Region {
                            path: remap_coverage_path(path.clone(), self.path_remapping.as_deref()),
                            loc: region.loc.clone(),
                            info: region_info(region, &resolved),
                        })
                    })
                    .collect();
                let name = instr_prof
                    .symtab
                    .get(func.header.name_hash)
                    .map_or_else(String::new, |name| normalize_name(name));
                records.insert(
                    func.header.name_hash,
                    func.header.fn_hash,
                    FunctionRecord { name, regions },
                );
            }
        }
        Ok(records)
    }
}

fn enable_debug_logging() -> anyhow::Result<()> {
    let fmt = tracing_subscriber::fmt::Layer::default();
    let subscriber = fmt
        .with_filter(filter_fn(|metadata| metadata.target().contains("llvm_profparser")))
        .with_subscriber(Registry::default());
    tracing::subscriber::set_global_default(subscriber)?;
    Ok(())
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    match opts.cmd {
        Command::Show { show } => show.run(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_tested_lines(count: usize) -> LineCoverage {
        LineCoverage { lines: (1..=count).map(|l| (l, LineCoverageStatus::Tested)).collect() }
    }

    #[test]
    fn fully_tested_lines_with_fully_taken_branch_stay_fully_tested() {
        let branches = BranchCoverage { tested: 2, untested: 0, annotated: 0 };
        assert_eq!(
            FunctionCoverageStatus::new(&all_tested_lines(1), &branches),
            FunctionCoverageStatus::FullyTested
        );
    }

    #[test]
    fn fully_tested_lines_with_untested_branch_arm_become_partially_tested() {
        let branches = BranchCoverage { tested: 1, untested: 1, annotated: 0 };
        assert_eq!(
            FunctionCoverageStatus::new(&all_tested_lines(1), &branches),
            FunctionCoverageStatus::PartiallyTested
        );
    }

    #[test]
    fn annotated_branch_arm_keeps_function_from_being_fully_tested() {
        // Annotations are reported separately, see `get_annotation_status`.
        let branches = BranchCoverage { tested: 1, untested: 0, annotated: 1 };
        assert_eq!(
            FunctionCoverageStatus::new(&all_tested_lines(1), &branches),
            FunctionCoverageStatus::PartiallyTested
        );
    }

    #[test]
    fn region_info_marks_zero_counters_of_branches_as_folded() {
        // `input && false`: the compiler knows that the literal is never true.
        let region = CounterMappingRegion {
            kind: RegionKind::Branch,
            count: Counter::default(),
            false_count: Counter::instrumentation(0),
            file_id: 0,
            expanded_file_id: 0,
            loc: loc(1, 1),
            mcdc_params: None,
        };
        let resolved = HashMap::from([(Counter::default(), 0), (Counter::instrumentation(0), 2)]);

        let info = region_info(&region, &resolved);
        assert!(info.true_folded);
        assert!(!info.false_folded);
        assert_eq!(info.false_count, Some(2));
    }

    #[test]
    fn region_info_never_marks_code_regions_as_folded() {
        // Code that is never executed, e.g. after a `return`, can also have a zero counter.
        let region = CounterMappingRegion {
            kind: RegionKind::Code,
            count: Counter::default(),
            false_count: Counter::default(),
            file_id: 0,
            expanded_file_id: 0,
            loc: loc(1, 1),
            mcdc_params: None,
        };
        let info = region_info(&region, &HashMap::from([(Counter::default(), 0)]));
        assert!(!info.true_folded && !info.false_folded);
    }

    #[test]
    fn untested_function_with_untested_branch_stays_fully_untested() {
        let lines = LineCoverage { lines: vec![(1, LineCoverageStatus::Untested)] };
        let branches = BranchCoverage { tested: 0, untested: 2, annotated: 0 };
        assert_eq!(
            FunctionCoverageStatus::new(&lines, &branches),
            FunctionCoverageStatus::FullyUntested
        );
    }

    #[test]
    fn function_without_branches_keeps_its_line_status() {
        assert_eq!(
            FunctionCoverageStatus::new(&all_tested_lines(1), &BranchCoverage::default()),
            FunctionCoverageStatus::FullyTested
        );
    }

    fn loc(line_start: usize, line_end: usize) -> SourceLocation {
        SourceLocation { line_start, column_start: 1, line_end, column_end: 1 }
    }

    /// An annotation for the whole of lines `start..=end`.
    fn lines_annotation(start: usize, end: usize) -> Annotation {
        let span = AnnotationSpan { start_line: start, start_col: 1, end_line: end, end_col: 1000 };
        Annotation { span, unused: true }
    }

    /// An annotation for columns `start_col..end_col` of `line`.
    fn columns_annotation(line: usize, start_col: usize, end_col: usize) -> Annotation {
        let span = AnnotationSpan { start_line: line, start_col, end_line: line, end_col };
        Annotation { span, unused: true }
    }

    fn columns(line: usize, column_start: usize, column_end: usize) -> SourceLocation {
        SourceLocation { line_start: line, column_start, line_end: line, column_end }
    }

    #[test]
    fn normalize_name_removes_crate_hashes() {
        // `<u32>::abs_diff` from two separate compilations of `core`.
        let first = normalize_name("_RNvMs6_NtCslH8vsGE0CQU_4core3numm8abs_diff");
        let second = normalize_name("_RNvMs6_NtCs7JbMdGCVdSh_4core3numm8abs_diff");
        assert_eq!(first, second);
        assert_eq!(first, "<u32>::abs_diff");
    }

    #[test]
    #[allow(non_snake_case)]
    fn normalize_name_keeps_names_that_contain_Cs() {
        // From the review of https://github.com/ferrocene/ferrocene/pull/2569.
        assert_ne!(
            normalize_name("_RNvCs8tNMEVSyZi6_4boop8wonkyCsa"),
            normalize_name("_RNvCs8tNMEVSyZi6_4boop8wonkyCsb")
        );
        assert_ne!(
            normalize_name("_RNvMCs8tNMEVSyZi6_4boopNtB2_11CsIsADegree10university"),
            normalize_name("_RNvMCs8tNMEVSyZi6_4boopNtB2_11CsIsADegree3fun")
        );
    }

    #[test]
    fn normalize_name_keeps_names_that_are_not_mangled() {
        assert_eq!(normalize_name("main"), "main");
    }

    fn branch_info(true_count: i64, false_count: i64) -> RegionInfo {
        RegionInfo {
            kind: RegionKind::Branch,
            true_count,
            false_count: Some(false_count),
            true_folded: false,
            false_folded: false,
        }
    }

    /// A record with a single branch on line 2 of `lib.rs`.
    fn branch_record(name: &str, true_count: i64, false_count: i64) -> FunctionRecord {
        FunctionRecord {
            name: name.into(),
            regions: vec![Region {
                path: "lib.rs".into(),
                loc: loc(2, 2),
                info: branch_info(true_count, false_count),
            }],
        }
    }

    /// Counts of the only branch on line 2.
    fn branch_counts(records: &FunctionRecords) -> (i64, Option<i64>) {
        let by_location = regions_by_location(&records.records);
        let [info] = by_location[Path::new("lib.rs")][&loc(2, 2)][..] else {
            panic!("expected exactly one region");
        };
        (info.true_count, info.false_count)
    }

    #[test]
    fn function_from_two_object_files_is_counted_once() {
        // Both executables link the same function, and the profile has one set of counters for it.
        let mut records = FunctionRecords::default();
        records.insert(1, 10, branch_record("shared", 1, 1));
        records.insert(1, 10, branch_record("shared", 1, 1));
        assert_eq!(records.records.len(), 1);
        assert_eq!(branch_counts(&records), (1, Some(1)));
    }

    #[test]
    fn compiled_function_replaces_placeholder_for_unused_function() {
        // `rustc` emits a placeholder with a zero function hash for functions it didn't compile.
        for placeholder_first in [true, false] {
            let mut records = FunctionRecords::default();
            let placeholder = (1, 0, branch_record("f", 0, 0));
            let compiled = (1, 10, branch_record("f", 3, 0));
            let (first, second) =
                if placeholder_first { (placeholder, compiled) } else { (compiled, placeholder) };
            records.insert(first.0, first.1, first.2);
            records.insert(second.0, second.1, second.2);
            assert_eq!(records.records.len(), 1, "placeholder first: {placeholder_first}");
            assert_eq!(
                branch_counts(&records),
                (3, Some(0)),
                "placeholder first: {placeholder_first}"
            );
        }
    }

    #[test]
    fn different_functions_at_the_same_location_are_added_up() {
        // For example two instances of a generic function.
        let mut records = FunctionRecords::default();
        records.insert(1, 10, branch_record("f::<u8>", 1, 0));
        records.insert(2, 10, branch_record("f::<u16>", 0, 1));
        assert_eq!(branch_counts(&records), (1, Some(1)));
    }

    #[test]
    fn the_same_region_twice_in_one_record_stays_separate() {
        // `twice!(c)` for `macro_rules! twice { ($c:expr) => { if $c {..} + if $c {..} } }`
        let mut record = branch_record("f", 1, 0);
        record.regions.push(record.regions[0].clone());
        let by_location = regions_by_location([&record]);
        let infos = &by_location[Path::new("lib.rs")];
        assert_eq!(infos[&loc(2, 2)].len(), 2);
        assert_eq!(
            count_branches(infos, &mut []),
            BranchCoverage { tested: 2, untested: 2, annotated: 0 }
        );
    }

    #[test]
    fn instances_of_a_generic_function_are_added_up_region_by_region() {
        let instance = |name: &str, first: (i64, i64), second: (i64, i64)| {
            let mut record = branch_record(name, first.0, first.1);
            record.regions.push(branch_record(name, second.0, second.1).regions.remove(0));
            record
        };
        let records = [instance("f::<u8>", (1, 0), (0, 0)), instance("f::<u16>", (0, 1), (2, 0))];
        let by_location = regions_by_location(&records);
        let counts: Vec<_> = by_location[Path::new("lib.rs")][&loc(2, 2)]
            .iter()
            .map(|info| (info.true_count, info.false_count))
            .collect();
        assert_eq!(counts, [(1, Some(1)), (2, Some(0))]);
    }

    /// A record whose regions are given as `(kind, first line, last line)`, all in `path`.
    fn record_in(path: &str, name: &str, regions: &[(RegionKind, usize, usize)]) -> FunctionRecord {
        let regions = regions
            .iter()
            .map(|&(kind, line_start, line_end)| Region {
                path: path.into(),
                loc: loc(line_start, line_end),
                info: RegionInfo {
                    kind,
                    true_count: 1,
                    false_count: (kind == RegionKind::Branch).then_some(1),
                    true_folded: false,
                    false_folded: false,
                },
            })
            .collect();
        FunctionRecord { name: name.into(), regions }
    }

    /// A record of a function that spans `lines` of `lib.rs`.
    fn record(name: &str, lines: std::ops::RangeInclusive<usize>) -> FunctionRecord {
        record_in("lib.rs", name, &[(RegionKind::Code, *lines.start(), *lines.end())])
    }

    fn symbol<'a>(name: &'a str, lines: std::ops::RangeInclusive<usize>) -> SymbolLocation<'a> {
        SymbolLocation {
            path: Path::new("lib.rs"),
            start_line: *lines.start(),
            end_line: *lines.end(),
            name,
        }
    }

    #[test]
    fn nested_function_belongs_only_to_itself() {
        // `fn outer() { fn inner() { .. } inner() }`
        let symbols = [symbol("fixture::outer", 9..=15), symbol("fixture::outer::inner", 11..=13)];
        let records = [record("fixture::outer", 9..=15), record("fixture::outer::inner", 11..=13)];
        assert_eq!(assign_records(&symbols, &records), [vec![0], vec![1]]);
    }

    #[test]
    fn functions_on_the_same_line_are_told_apart() {
        // `pub fn adjacent_plain() -> u8 { 8 } pub fn adjacent_cond(b: bool) -> bool { .. }`
        let symbols =
            [symbol("fixture::adjacent_plain", 22..=22), symbol("fixture::adjacent_cond", 22..=22)];
        let records =
            [record("fixture::adjacent_plain", 22..=22), record("fixture::adjacent_cond", 22..=22)];
        assert_eq!(assign_records(&symbols, &records), [vec![0], vec![1]]);
    }

    #[test]
    fn functions_from_the_same_macro_are_told_apart() {
        // In `core` `uint_impl!` defines `abs_diff` for each integer type
        // on the same lines.
        let symbols = [symbol("<u8>::abs_diff", 100..=110), symbol("<u16>::abs_diff", 100..=110)];
        let records = [record("<u8>::abs_diff", 100..=110), record("<u16>::abs_diff", 100..=110)];
        assert_eq!(assign_records(&symbols, &records), [vec![0], vec![1]]);
    }

    #[test]
    fn closure_belongs_to_the_function_named_like_it() {
        // Closures aren't in the symbol report, and the closures of functions
        // defined by the same macro have the same lines.
        let symbols = [symbol("<u8>::f", 100..=110), symbol("<u16>::f", 100..=110)];
        let records = [
            record("<u8>::f", 100..=110),
            record("<u16>::f", 100..=110),
            record("<u16>::f::{closure#0}", 104..=106),
            record("<u16>::f::{closure#0}::{closure#0}", 105..=105),
        ];
        assert_eq!(assign_records(&symbols, &records), [vec![0], vec![1, 2, 3]]);
    }

    #[test]
    fn instances_of_a_generic_function_belong_to_it() {
        let symbols = [symbol("plain", 1..=5), symbol("", 10..=20)];
        let records =
            [record("plain", 1..=5), record("g::<u8>", 10..=20), record("g::<u16>", 10..=20)];
        assert_eq!(assign_records(&symbols, &records), [vec![0], vec![1, 2]]);
    }

    #[test]
    fn record_without_a_matching_name_belongs_to_the_innermost_function_around_it() {
        // A non-generic function has two inner generic functions and a closure.
        let symbols = [symbol("", 1..=30), symbol("", 10..=20), symbol("h", 40..=50)];
        let records = [
            record("outer::<u8>", 1..=30),
            record("outer::<u8>::inner::<u8>", 10..=20),
            record("", 12..=14),
            record("h::{closure#0}", 42..=44),
        ];
        assert_eq!(assign_records(&symbols, &records), [vec![0], vec![1, 2], vec![3]]);
    }

    #[test]
    fn functions_with_the_same_lines_share_records_without_a_matching_name() {
        // `#[derive(Clone, PartialEq)]` on a generic type.
        let symbols = [symbol("", 5..=5), symbol("", 5..=5)];
        let records = [record("<S<u8> as Clone>::clone", 5..=5)];
        assert_eq!(assign_records(&symbols, &records), [vec![0], vec![0]]);
    }

    #[test]
    fn branch_regions_do_not_move_a_record_out_of_its_function() {
        // A macro can produce a branch that starts in its definition,
        // far before the function body.
        let symbols = [symbol("", 1..=30), symbol("", 10..=20)];
        let records = [record_in(
            "lib.rs",
            "g::<u8>",
            &[(RegionKind::Code, 10, 20), (RegionKind::Branch, 2, 12)],
        )];
        assert_eq!(assign_records(&symbols, &records), [vec![], vec![0]]);
    }

    #[test]
    fn records_belong_only_to_functions_in_their_file() {
        let symbols = [symbol("", 1..=10)];
        let records = [record_in("other.rs", "g::<u8>", &[(RegionKind::Code, 2, 4)])];
        assert_eq!(assign_records(&symbols, &records), [Vec::<usize>::new()]);
    }

    #[test]
    fn count_branches_counts_both_arms_separately() {
        let mut infos = BTreeMap::new();
        infos.insert(
            loc(2, 2),
            vec![RegionInfo {
                kind: RegionKind::Branch,
                true_count: 3,
                false_count: Some(0),
                true_folded: false,
                false_folded: false,
            }],
        );

        assert_eq!(
            count_branches(&infos, &mut []),
            BranchCoverage { tested: 1, untested: 1, annotated: 0 }
        );
    }

    #[test]
    fn count_branches_skips_folded_arms_without_using_annotations() {
        let mut infos = BTreeMap::new();
        infos.insert(
            loc(2, 2),
            vec![RegionInfo {
                kind: RegionKind::Branch,
                true_count: 0,
                false_count: Some(2),
                true_folded: true,
                false_folded: false,
            }],
        );
        let mut annotations = [lines_annotation(2, 2)];

        assert_eq!(
            count_branches(&infos, &mut annotations),
            BranchCoverage { tested: 1, untested: 0, annotated: 0 }
        );
        assert!(annotations[0].unused);
    }

    #[test]
    fn count_branches_counts_regions_outside_the_function_lines() {
        // A branch from a macro can start in the macro's definition, before the function.
        let mut infos = BTreeMap::new();
        infos.insert(loc(10, 10), vec![branch_info(1, 0)]);

        assert_eq!(
            count_branches(&infos, &mut []),
            BranchCoverage { tested: 1, untested: 1, annotated: 0 }
        );
    }

    #[test]
    fn count_branches_counts_a_multiline_branch_region_once() {
        // A branch region spanning lines 2..=3 is deduplicated by its unique
        // `SourceLocation`, not double-counted even though it covers two lines.
        let mut infos = BTreeMap::new();
        infos.insert(
            loc(2, 3),
            vec![RegionInfo {
                kind: RegionKind::Branch,
                true_count: 1,
                false_count: Some(1),
                true_folded: false,
                false_folded: false,
            }],
        );

        assert_eq!(
            count_branches(&infos, &mut []),
            BranchCoverage { tested: 2, untested: 0, annotated: 0 }
        );
    }

    #[test]
    fn count_branches_buckets_untested_arm_on_annotated_line_as_annotated() {
        let mut infos = BTreeMap::new();
        infos.insert(
            loc(2, 2),
            vec![RegionInfo {
                kind: RegionKind::Branch,
                true_count: 3,
                false_count: Some(0),
                true_folded: false,
                false_folded: false,
            }],
        );

        assert_eq!(
            count_branches(&infos, &mut [lines_annotation(2, 2)]),
            BranchCoverage { tested: 1, untested: 0, annotated: 1 }
        );
    }

    /// Computes coverage of a 5-line function.
    ///
    /// `lines` are `(line, count)`, and `branches` are `(line, true_count, false_count)`.
    fn coverage_with_annotations(
        test_name: &str,
        lines: &[(usize, usize)],
        branches: &[(usize, i64, i64)],
        annotations: &mut Vec<Annotation>,
    ) -> FunctionCoverage {
        let mut regions = vec![];
        for &(line, count) in lines {
            regions.push(Region {
                path: "lib.rs".into(),
                loc: loc(line, line),
                info: RegionInfo { true_count: count as i64, ..code_info() },
            });
        }
        for &(line, true_count, false_count) in branches {
            regions.push(Region {
                path: "lib.rs".into(),
                loc: SourceLocation {
                    line_start: line,
                    column_start: 5,
                    line_end: line,
                    column_end: 9,
                },
                info: branch_info(true_count, false_count),
            });
        }
        let record = FunctionRecord { name: "f".into(), regions };
        coverage_of(test_name, 1..=5, &[record], annotations)
    }

    fn code_info() -> RegionInfo {
        RegionInfo {
            kind: RegionKind::Code,
            true_count: 1,
            false_count: None,
            true_folded: false,
            false_folded: false,
        }
    }

    /// Computes the coverage of `lines` of a temporary `lib.rs` from `records`, the records of
    /// the function. Their regions must be in `lib.rs`.
    fn coverage_of(
        test_name: &str,
        lines: std::ops::RangeInclusive<usize>,
        records: &[FunctionRecord],
        annotations: &mut Vec<Annotation>,
    ) -> FunctionCoverage {
        let dir =
            std::env::temp_dir().join(format!("blanket-test-{test_name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let file = dir.join("lib.rs");
        std::fs::write(&file, "").unwrap();

        let mut records = records.to_vec();
        for region in records.iter_mut().flat_map(|record| &mut record.regions) {
            assert_eq!(region.path, Path::new("lib.rs"));
            region.path = file.clone();
        }
        let coverage = get_coverage(
            Span { filename: "lib.rs".into(), start_line: *lines.start(), end_line: *lines.end() },
            &dir,
            "f".into(),
            Some(annotations),
            &HashSet::from([file.as_path()]),
            &regions_by_location(&records),
        )
        .unwrap();
        std::fs::remove_dir_all(&dir).ok();
        coverage
    }

    #[test]
    fn missed_branch_without_annotation_prevents_full_annotation() {
        let mut annotations = vec![lines_annotation(2, 2)];
        let coverage = coverage_with_annotations(
            "annotated-line",
            &[(1, 1), (2, 0), (4, 1)],
            &[(4, 1, 0)],
            &mut annotations,
        );
        assert_eq!(coverage.annotated, Annotated::Partially);
        assert_eq!(coverage.branches, BranchCoverage { tested: 1, untested: 1, annotated: 0 });
        assert!(!annotations[0].unused);
    }

    #[test]
    fn annotation_covers_missed_branch_on_tested_line() {
        let mut annotations = vec![lines_annotation(4, 5)];
        let coverage = coverage_with_annotations(
            "annotated-branch",
            &[(1, 1), (4, 1)],
            &[(4, 1, 0)],
            &mut annotations,
        );
        assert_eq!(coverage.status, FunctionCoverageStatus::PartiallyTested);
        assert_eq!(coverage.annotated, Annotated::Fully);
        assert_eq!(coverage.branches, BranchCoverage { tested: 1, untested: 0, annotated: 1 });
        assert!(!annotations[0].unused);
        // The line itself was executed.
        assert!(coverage.lines.lines.contains(&(4, LineCoverageStatus::Tested)));
        assert!(coverage.regions[&4].iter().all(|range| range.annotated));
        assert!(coverage.regions[&1].iter().all(|range| !range.annotated));
    }

    #[test]
    fn annotation_covers_missed_branches_on_untested_line() {
        let mut annotations = vec![lines_annotation(2, 4)];
        let coverage = coverage_with_annotations(
            "annotated-both",
            &[(1, 1), (2, 1), (4, 0)],
            &[(2, 0, 1), (4, 0, 0)],
            &mut annotations,
        );
        assert_eq!(coverage.annotated, Annotated::Fully);
        assert_eq!(coverage.branches, BranchCoverage { tested: 1, untested: 0, annotated: 3 });
    }

    #[test]
    fn annotation_is_unused_if_all_its_branches_are_tested() {
        let mut annotations = vec![lines_annotation(4, 4)];
        let coverage = coverage_with_annotations(
            "annotated-unused",
            &[(1, 1), (4, 1)],
            &[(4, 1, 1)],
            &mut annotations,
        );
        assert_eq!(coverage.annotated, Annotated::Not);
        assert!(annotations[0].unused);
    }

    /// The regions of `black_box(7); a && b` on line 2, where `b` is never false, and the
    /// annotation applies to `black_box(7)`, columns 5 to 17.
    fn statements_on_one_line(annotations: &mut Vec<Annotation>, a_count: i64) -> FunctionCoverage {
        let region = |loc, info| Region { path: "lib.rs".into(), loc, info };
        let regions = vec![
            region(loc(1, 1), code_info()),
            region(columns(2, 5, 20), RegionInfo { true_count: 2, ..code_info() }),
            region(columns(2, 24, 25), RegionInfo { true_count: a_count, ..code_info() }),
            region(columns(2, 19, 20), branch_info(1, 1)),
            region(columns(2, 24, 25), branch_info(1, 0)),
        ];
        let record = FunctionRecord { name: "f".into(), regions };
        coverage_of("statements-on-one-line", 1..=2, &[record], annotations)
    }

    #[test]
    fn annotation_does_not_cover_a_branch_after_its_code_on_the_same_line() {
        let mut annotations = vec![columns_annotation(2, 5, 17)];
        let coverage = statements_on_one_line(&mut annotations, 1);
        assert_eq!(coverage.branches, BranchCoverage { tested: 3, untested: 1, annotated: 0 });
        assert_eq!(coverage.annotated, Annotated::Not);
        assert_eq!(coverage.status, FunctionCoverageStatus::PartiallyTested);
        assert!(annotations[0].unused);
        assert!(coverage.regions[&2].iter().all(|range| !range.annotated));
    }

    #[test]
    fn annotation_of_the_whole_line_covers_the_branch() {
        let mut annotations = vec![columns_annotation(2, 5, 25)];
        let coverage = statements_on_one_line(&mut annotations, 1);
        assert_eq!(coverage.branches, BranchCoverage { tested: 3, untested: 0, annotated: 1 });
        assert_eq!(coverage.annotated, Annotated::Fully);
        assert!(!annotations[0].unused);
    }

    #[test]
    fn annotation_does_not_cover_untested_code_after_its_code_on_the_same_line() {
        let mut annotations = vec![columns_annotation(2, 5, 17)];
        let coverage = statements_on_one_line(&mut annotations, 0);
        assert!(coverage.lines.lines.contains(&(2, LineCoverageStatus::Untested)));
        assert!(annotations[0].unused);
    }

    #[test]
    fn annotation_of_untested_code_on_a_line_annotates_the_line() {
        let mut annotations = vec![columns_annotation(2, 24, 25)];
        let coverage = statements_on_one_line(&mut annotations, 0);
        assert!(coverage.lines.lines.contains(&(2, LineCoverageStatus::Annotated)));
        assert!(!annotations[0].unused);
    }

    #[test]
    fn annotation_of_part_of_the_untested_code_on_a_line_is_used() {
        let region = |loc, count| Region {
            path: "lib.rs".into(),
            loc,
            info: RegionInfo { true_count: count, ..code_info() },
        };
        let regions =
            vec![region(loc(1, 1), 1), region(columns(2, 5, 9), 0), region(columns(2, 12, 16), 0)];
        let record = FunctionRecord { name: "f".into(), regions };
        let mut annotations = vec![columns_annotation(2, 5, 9)];
        let coverage = coverage_of("partly-annotated-line", 1..=2, &[record], &mut annotations);
        assert!(coverage.lines.lines.contains(&(2, LineCoverageStatus::Untested)));
        assert_eq!(coverage.annotated, Annotated::Not);
        assert!(!annotations[0].unused);
    }

    #[test]
    fn missed_branch_does_not_make_its_line_untested() {
        // `if let Some(_) = v {`, and `v` is always `None`.
        let coverage = coverage_with_annotations(
            "line-missed-branch",
            &[(1, 1), (4, 1)],
            &[(4, 0, 1)],
            &mut vec![],
        );
        assert!(coverage.lines.lines.contains(&(4, LineCoverageStatus::Tested)));
        assert_eq!(coverage.status, FunctionCoverageStatus::PartiallyTested);
        assert_eq!(coverage.branches, BranchCoverage { tested: 1, untested: 1, annotated: 0 });
    }

    #[test]
    fn tested_branch_does_not_make_its_line_tested() {
        let coverage = coverage_with_annotations(
            "line-tested-branch",
            &[(1, 1), (4, 0)],
            &[(4, 1, 1)],
            &mut vec![],
        );
        assert!(coverage.lines.lines.contains(&(4, LineCoverageStatus::Untested)));
    }

    #[test]
    fn line_with_only_a_branch_is_ignored() {
        for (true_count, false_count) in [(0, 1), (1, 0)] {
            let coverage = coverage_with_annotations(
                "line-only-branch",
                &[(1, 1)],
                &[(4, true_count, false_count)],
                &mut vec![],
            );
            assert!(coverage.lines.lines.contains(&(4, LineCoverageStatus::Ignored)));
            // The branch still counts.
            assert_eq!(coverage.status, FunctionCoverageStatus::PartiallyTested);
            assert_eq!(coverage.branches, BranchCoverage { tested: 1, untested: 1, annotated: 0 });
        }
    }

    #[test]
    fn negative_branch_count_is_not_tested() {
        for (true_count, false_count) in [(-1, 1), (1, -1)] {
            let coverage = coverage_with_annotations(
                "negative-count",
                &[(1, 1), (4, 1)],
                &[(4, true_count, false_count)],
                &mut vec![],
            );
            assert_eq!(coverage.status, FunctionCoverageStatus::PartiallyTested);
        }
    }

    /// A record with a `Code` region on each of `lines`, given as `(line, count)`.
    fn lines_record(name: &str, lines: &[(usize, i64)]) -> FunctionRecord {
        let regions = lines
            .iter()
            .map(|&(line, count)| Region {
                path: "lib.rs".into(),
                loc: loc(line, line),
                info: RegionInfo { true_count: count, ..code_info() },
            })
            .collect();
        FunctionRecord { name: name.into(), regions }
    }

    #[test]
    fn functions_from_the_same_macro_get_their_own_line_coverage() {
        // From https://github.com/ferrocene/ferrocene/pull/2569:
        //
        // 1 macro_rules! make_thing {
        // 2     ($name:ident, $t:ty) => {
        // 3         pub fn $name(flag: bool, x: $t) -> $t {
        // 4             if flag {
        // 5                 x.wrapping_add(1)
        // 6             } else {
        // 7                 x.wrapping_sub(1)
        // 8             }
        // 9         }
        //   ..
        //   make_thing!(thing_u8, u8);   // only called with `true`
        //   make_thing!(thing_u32, u32); // only called with `false`
        let symbols = [symbol("sample::thing_u8", 3..=9), symbol("sample::thing_u32", 3..=9)];
        let records = [
            lines_record("sample::thing_u8", &[(3, 1), (4, 1), (5, 1), (7, 0), (9, 1)]),
            lines_record("sample::thing_u32", &[(3, 1), (4, 1), (5, 0), (7, 1), (9, 1)]),
        ];
        let assigned = assign_records(&symbols, &records);
        let coverage = |index: usize| {
            let own: Vec<_> = assigned[index].iter().map(|&i| records[i].clone()).collect();
            coverage_of(&format!("make-thing-{index}"), 3..=9, &own, &mut vec![]).lines.lines
        };

        let thing_u8 = coverage(0);
        assert!(thing_u8.contains(&(5, LineCoverageStatus::Tested)));
        assert!(thing_u8.contains(&(7, LineCoverageStatus::Untested)));
        let thing_u32 = coverage(1);
        assert!(thing_u32.contains(&(5, LineCoverageStatus::Untested)));
        assert!(thing_u32.contains(&(7, LineCoverageStatus::Tested)));
    }

    #[test]
    fn lines_of_a_nested_function_do_not_count_for_the_outer_one() {
        // 1 fn outer() {
        // 2     fn inner() {
        // 3         ..
        // 4     }
        // 5 }
        let outer = lines_record("outer", &[(1, 1), (5, 1)]);
        let coverage = coverage_of("nested-lines", 1..=5, &[outer], &mut vec![]);
        assert_eq!(
            coverage.lines.lines[1..4].iter().map(|(_, status)| status).collect::<Vec<_>>(),
            [
                &LineCoverageStatus::Ignored,
                &LineCoverageStatus::Ignored,
                &LineCoverageStatus::Ignored
            ]
        );
        assert_eq!(coverage.status, FunctionCoverageStatus::FullyTested);
    }

    #[test]
    fn function_without_records_is_ignored() {
        let coverage = coverage_of("no-records", 1..=5, &[], &mut vec![]);
        assert_eq!(coverage.status, FunctionCoverageStatus::FullyIgnored);
    }

    #[test]
    fn branches_of_a_function_outside_its_lines_count() {
        // A branch from a macro that starts in the macro's definition, before the function.
        let mut record = lines_record("f", &[(10, 1), (11, 1)]);
        record.regions.push(Region {
            path: "lib.rs".into(),
            loc: loc(2, 3),
            info: branch_info(1, 0),
        });
        let coverage = coverage_of("outside-lines", 10..=11, &[record], &mut vec![]);
        assert_eq!(coverage.branches, BranchCoverage { tested: 1, untested: 1, annotated: 0 });
        assert_eq!(coverage.status, FunctionCoverageStatus::PartiallyTested);
        assert!(coverage.regions.values().flatten().all(|range| range.loc != loc(2, 3)));
    }
}
