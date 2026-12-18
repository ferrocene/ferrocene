//! Tests Blanket, which makes part of the coverage pipeline, on a real profile.
//!
//! `fixture.rs` is a library with the kinds of functions that are hard to tell apart in a
//! coverage profile, e.g. nested functions, functions on the same line, functions from the same
//! macro, instances of a generic function, and branches that span from a macro's definition to its
//! call. `first.rs` and `second.rs` are two executables that link the library and call its
//! functions.
//!
//! This test compiles them with coverage instrumentation, runs them to get a profile, makes
//! a symbol report for the library, and checks the coverage that Blanket reports for each function.

//@ needs-profiler-runtime
//@ ignore-cross-compile

use std::collections::BTreeMap;
use std::path::PathBuf;

use run_make_support::path_helpers::build_root;
use run_make_support::{bin_name, cmd, cwd, llvm_profdata, rfs, rust_lib_name, rustc};

fn main() {
    let coverage = ["-Cinstrument-coverage", "-Zcoverage-options=condition"];
    rustc().edition("2024").args(coverage).crate_type("rlib").input("fixture.rs").run();
    for name in ["first", "second"] {
        rustc()
            .edition("2024")
            .args(coverage)
            .extern_("fixture", rust_lib_name("fixture"))
            .input(format!("{name}.rs"))
            .run();
        cmd(cwd().join(bin_name(name))).env("LLVM_PROFILE_FILE", format!("{name}.profraw")).run();
    }
    llvm_profdata()
        .merge()
        .arg("-sparse")
        .output("merged.profdata")
        .input("first.profraw")
        .input("second.profraw")
        .run();

    let mut symbol_report = cmd(tools_bin(stage()).join(bin_name("symbol-report")));
    for (k, maybe_v) in rustc().into_raw_command().get_envs() {
        if let Some(v) = maybe_v {
            symbol_report.env(k, v);
        }
    }
    let symbols = symbol_report
        .env("SYMBOL_REPORT_CRATES", "fixture")
        .args(["fixture.rs", "--edition=2024", "--crate-type=lib", "--crate-name=fixture"])
        .args(["--emit=metadata", "--out-dir=symbol-report-out"])
        .run()
        .stdout_utf8();
    rfs::write("symbols.json", symbols);

    // Blanket is a bootstrap tool, always built by the stage 0 compiler, and tools go in the
    // directory of the stage that their compiler builds.
    let output = cmd(tools_bin(1).join(bin_name("blanket")))
        .args(["show", "--ferrocene-src", ".", "--report", "symbols.json"])
        .args(["--instr-profile", "merged.profdata", "--html-out", "report.html"])
        .args(["--object", &bin_name("first"), "--object", &bin_name("second")])
        .run()
        .stdout_utf8();
    assert!(!output.contains("warning: no coverage records"), "{output}");
    // See `fixture::chained_late` below.
    let outside = "warning: 1 branch location(s) of fixture::chained_late end outside of its lines";
    assert!(output.contains(outside), "{output}");

    let html = rfs::read_to_string("report.html");
    let actual = functions(&html);
    let expected = BTreeMap::from(expected().map(|(name, coverage)| (name.to_owned(), coverage)));
    assert_eq!(actual, expected, "\n{output}");
    assert_eq!(annotations(&html), BTreeMap::from(expected_annotations()), "\n{output}");
}

/// The functions with annotations, with their annotation class in the report, and their number of
/// annotated lines and annotated branch arms.
fn expected_annotations() -> [(String, (String, usize, usize)); 1] {
    [("fixture::scoped".into(), ("partial-annotation".into(), 1, 1))]
}

fn annotations(html: &str) -> BTreeMap<String, (String, usize, usize)> {
    let mut annotations = BTreeMap::new();
    for details in html.split("<details ").skip(1) {
        let class = &details[details.find("class=\"").unwrap() + 7..];
        let class = &class[..class.find('"').unwrap()];
        let class = class.split(' ').find(|class| class.ends_with("annotation")).unwrap_or("");
        let name_start = details.find("<code>").unwrap() + "<code>".len();
        let name = &details[name_start..name_start + details[name_start..].find('<').unwrap()];
        let lines = details.matches(r#"class="line line-annotated""#).count();
        let branches = details.find(" branch-annotated=\"").unwrap() + 19;
        let branches =
            details[branches..][..details[branches..].find('"').unwrap()].parse().unwrap();
        if !class.is_empty() || lines > 0 || branches > 0 {
            annotations.insert(name.to_owned(), (class.to_owned(), lines, branches));
        }
    }
    annotations
}

/// Coverage of a function, as Blanket's HTML report gives it.
#[derive(Debug, PartialEq)]
struct Coverage {
    status: &'static str,
    tested_lines: usize,
    untested_lines: Vec<usize>,
    tested_branches: usize,
    untested_branches: usize,
}

fn coverage(
    status: &'static str,
    (tested_lines, untested_lines): (usize, &[usize]),
    (tested_branches, untested_branches): (usize, usize),
) -> Coverage {
    let untested_lines = untested_lines.to_vec();
    Coverage { status, tested_lines, untested_lines, tested_branches, untested_branches }
}

/// Lines are the number of tested lines and the numbers of the untested ones. A line is only
/// tested if all of its code ran.
///
/// Branches are `(tested, untested)` arms, as `llvm-cov` counts them, except that the instances of
/// a generic function are added up.
fn expected() -> [(&'static str, Coverage); 20] {
    [
        ("fixture::straight", coverage("fully-tested", (3, &[]), (0, 0))),
        // Only the inner function has branches.
        ("fixture::outer", coverage("fully-tested", (3, &[]), (0, 0))),
        ("fixture::outer::inner", coverage("partially-tested", (3, &[]), (2, 2))),
        // `first` takes one arm and `second` the other.
        ("fixture::shared", coverage("fully-tested", (3, &[]), (2, 0))),
        // Both functions are on the same line.
        ("fixture::adjacent_plain", coverage("fully-tested", (1, &[]), (0, 0))),
        ("fixture::adjacent_cond", coverage("partially-tested", (1, &[]), (2, 2))),
        // A macro that uses its argument twice gives two branches with the same span.
        ("fixture::duplicated", coverage("partially-tested", (3, &[]), (2, 2))),
        // `false` can never be true.
        ("fixture::literal", coverage("fully-tested", (3, &[]), (3, 0))),
        // Functions from the same macro have the same lines, but separate counters. `rustc` doesn't
        // record branches in code from macros.
        ("fixture::thing_u8", coverage("partially-tested", (4, &[43]), (0, 0))),
        ("fixture::thing_u32", coverage("partially-tested", (4, &[41]), (0, 0))),
        // `first` calls the instance for `u8` with `true`, and the one for `u32` with `false`.
        ("fixture::generic", coverage("fully-tested", (3, &[]), (2, 0))),
        // The closure belongs to the function.
        ("fixture::with_closure", coverage("fully-tested", (3, &[]), (0, 0))),
        // A function with only lifetime parameters is compiled once, and has a linkage name. `a` is
        // never returned.
        ("fixture::longest", coverage("partially-tested", (2, &[61]), (1, 1))),
        ("fixture::never_called", coverage("fully-untested", (0, &[64, 65, 66]), (0, 4))),
        // `chain!` uses `$b` twice. `rustc` gives the second `$b` its position in the macro
        // definition, so the branch for `b < c` starts there and ends at `c` in the call. It
        // belongs to the function that calls the macro, not to the ones in between.
        ("fixture::between", coverage("fully-tested", (3, &[]), (0, 0))),
        ("fixture::chained", coverage("partially-tested", (3, &[]), (2, 2))),
        // The branch from the macro also overlaps the one for `black_box(...)`.
        ("fixture::chained_overlap", coverage("partially-tested", (3, &[]), (4, 4))),
        // A macro defined after its call gives a branch that ends in the macro definition, after
        // the function.
        ("fixture::chained_late", coverage("partially-tested", (3, &[]), (2, 2))),
        ("fixture::after", coverage("fully-tested", (3, &[]), (0, 0))),
        // The annotation applies to the `if`, not to the rest of its line: `b` is never false.
        // The annotated lines and branch arms are in `expected_annotations`.
        ("fixture::scoped", coverage("partially-tested", (2, &[]), (4, 1))),
    ]
}

/// The coverage of each function in Blanket's HTML report.
fn functions(html: &str) -> BTreeMap<String, Coverage> {
    let attribute = |tag: &str, name: &str| -> String {
        let start = tag.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("no {name}"));
        let value = &tag[start + name.len() + 3..];
        value[..value.find('"').unwrap()].to_owned()
    };
    let number = |tag: &str, name: &str| attribute(tag, name).parse::<usize>().unwrap();

    let mut functions = BTreeMap::new();
    for details in html.split("<details ").skip(1) {
        let summary = &details[details.find("<summary ").unwrap()..];
        let summary = &summary[..summary.find('>').unwrap()];
        let name_start = details.find("<code>").unwrap() + "<code>".len();
        let name = &details[name_start..name_start + details[name_start..].find('<').unwrap()];
        let status = match attribute(details, "data-status").as_str() {
            "fully-tested" => "fully-tested",
            "partially-tested" => "partially-tested",
            "fully-untested" => "fully-untested",
            other => panic!("unexpected status {other}"),
        };
        functions.insert(
            name.to_owned(),
            Coverage {
                status,
                tested_lines: number(summary, "tested-lines"),
                untested_lines: details
                    .split(r#"class="line line-untested""#)
                    .skip(1)
                    .map(|line| number(line, "data-linenum"))
                    .collect(),
                tested_branches: number(summary, "branch-tested"),
                untested_branches: number(summary, "branch-untested"),
            },
        );
    }
    functions
}

/// The stage of the compiler under test.
fn stage() -> usize {
    let rustc_path: PathBuf = std::env::var_os("RUSTC").expect("RUSTC env var is not set").into();
    let rustc_path = rustc_path.strip_prefix(build_root()).unwrap().to_str().unwrap().to_owned();
    if rustc_path.contains("stage1") {
        1
    } else if rustc_path.contains("stage2") {
        2
    } else {
        panic!("Invalid RUSTC path");
    }
}

fn tools_bin(stage: usize) -> PathBuf {
    build_root().join(format!("stage{stage}-tools-bin"))
}
