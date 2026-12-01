// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: The Ferrocene Developers

use std::path::Path;

use build_helper::diff::diff_text;
use build_helper::symbol_report::SymbolReport;

use crate::core::builder::{Builder, CommandLineStep, RunConfig, ShouldRun};
use crate::core::config::TargetSelection;
use crate::ferrocene::{COVERAGE_TARGET_TUPLES, run};
use crate::utils::helpers;

// Check symbol report for a single target, defaulting to the host
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub(crate) struct CertifiedSymbols {
    target: TargetSelection,
}

impl CommandLineStep for CertifiedSymbols {
    type Output = ();

    fn should_run(run: ShouldRun<'_>) -> ShouldRun<'_> {
        run.path("ferrocene/doc/symbol-report")
    }

    fn is_default_step(_builder: &Builder<'_>) -> bool {
        false
    }

    fn make_run(run: RunConfig<'_>) {
        run.builder.ensure(CertifiedSymbols { target: run.target });
    }

    fn run(self, builder: &Builder<'_>) -> Self::Output {
        builder.info(&format!("Checking symbol report for {}", self.target));
        let actual_symbol_report_path = builder.ensure(run::CertifiedSymbols::new(
            builder,
            self.target,
            vec!["core".into(), "alloc".into(), "std".into()],
        ));

        if builder.config.dry_run() {
            return;
        }

        // generate the actual list of qualified functions
        let actual_symbol_report_content = builder.read(&actual_symbol_report_path);
        let actual_symbol_report =
            serde_json::from_str::<SymbolReport>(&actual_symbol_report_content).unwrap();
        let actual: Vec<String> = actual_symbol_report.to_qualified_fn_list();

        // load the expected list of qualified functions
        let expected_path_string = format!("ferrocene/doc/symbol-report/{}.csv", self.target);
        let expected_path = Path::new(&expected_path_string);

        if expected_path.is_file() {
            let mut expected: Vec<String> = Default::default();
            let expected_content = builder.read(expected_path);
            for qualified_name in expected_content.lines() {
                expected.push(qualified_name.to_string());
            }

            // compare the two
            if actual == expected {
                builder.info(&format!("Symbol report for {} is up to date.", self.target));
            } else {
                let actual_content = actual.join("\n");
                if builder.config.cmd.bless() {
                    std::fs::write(expected_path, actual_content).unwrap();
                    builder.info(&format!("Updated symbol report for {}", self.target));
                } else {
                    builder.info(&format!(
                        "Diff of {} and {}:",
                        expected_path.display(),
                        actual_symbol_report_path.display(),
                    ));

                    diff_text(&expected_content, &actual_content);

                    builder.info(&format!(
                        "The certified core symbol report is out of date. \
                        Run `./x test ferrocene-symbol-report --target {} --bless` to update it.",
                        self.target
                    ));
                    helpers::exit_process(1);
                }
            }
        } else {
            if builder.config.cmd.bless() {
                let actual_content = actual.join("\n");
                std::fs::write(expected_path, actual_content).unwrap();
                builder.info(&format!("Generated symbol report for {}", self.target));
                return;
            } else {
                builder.info(&format!(
                    "Symbol report for {} does not exist. \
                    Run `./x test ferrocene-symbol-report --target {} --bless` to generate it.",
                    self.target, self.target
                ));
                helpers::exit_process(1);
            }
        }
    }
}

// Check symbol reports for all targets which we generate coverage for in CI
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub(crate) struct AllCertifiedSymbols;

impl CommandLineStep for AllCertifiedSymbols {
    type Output = ();
    const IS_HOST: bool = true;

    fn should_run(run: ShouldRun<'_>) -> ShouldRun<'_> {
        run.alias("all-symbol-reports")
    }

    fn is_default_step(builder: &Builder<'_>) -> bool {
        builder.config.std_debug_assertions
    }

    fn make_run(run: RunConfig<'_>) {
        run.builder.ensure(AllCertifiedSymbols);
    }

    fn run(self, builder: &Builder<'_>) -> Self::Output {
        for target_tuple in COVERAGE_TARGET_TUPLES {
            builder.ensure(CertifiedSymbols { target: TargetSelection::from_user(target_tuple) });
        }
    }
}
