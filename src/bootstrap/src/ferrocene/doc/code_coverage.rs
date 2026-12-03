// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: The Ferrocene Developers

use crate::core::builder::{Builder, CommandLineStep, RunConfig, ShouldRun};
use crate::core::config::{FerroceneCoverageOutcomes, TargetSelection};
use crate::core::session::FileType;
use crate::ferrocene::code_coverage::CoverageOutcomesDir;

// List of targets that we generate coverage for in CI
const COVERAGE_TARGET_TUPLES: [&str; 13] = [
    "aarch64-rhivos2-linux-gnu",
    "aarch64-unknown-ferrocene.facade",
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-nto-qnx710",
    "aarch64-unknown-qnx",
    "armv7r-ferrocene.facade-eabihf",
    "thumbv7em-ferrocene.facade-eabi",
    "thumbv7em-ferrocene.facade-eabihf",
    "thumbv8m.main-ferrocene.facade-eabi",
    "thumbv8m.main-ferrocene.facade-eabihf",
    "x86_64-pc-nto-qnx710",
    "x86_64-pc-qnx",
    "x86_64-unknown-linux-gnu",
];

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub(crate) struct AllCoverageReports {
    pub(crate) target: TargetSelection,
}

impl CommandLineStep for AllCoverageReports {
    type Output = ();

    fn should_run(run: ShouldRun<'_>) -> ShouldRun<'_> {
        run.alias("ferrocene-coverage")
    }

    fn is_default_step(builder: &Builder<'_>) -> bool {
        !matches!(builder.config.ferrocene_coverage_outcomes, FerroceneCoverageOutcomes::Disabled)
    }

    fn make_run(run: RunConfig<'_>) {
        run.builder.ensure(AllCoverageReports { target: run.target });
    }

    fn run(self, builder: &Builder<'_>) -> Self::Output {
        if builder.config.dry_run() {
            return;
        }
        let Some(outcomes_dir) = builder.ensure(CoverageOutcomesDir) else {
            panic!("can't generate coverage report with ferrocene.coverage-outcomes=\"disabled\"");
        };

        builder.info("Copying coverage reports...");

        for target_tuple in COVERAGE_TARGET_TUPLES {
            let out_triple = target_tuple.replace("ferrocene.facade", "none");

            let src = outcomes_dir.join(target_tuple).join("certified-coverage-report.html");
            let out =
                builder.doc_out(self.target).join("coverage").join(out_triple).join("index.html");

            if !src.exists() {
                panic!(
                    "`x doc ferrocene-coverage` failed: no coverage report present in {} for target {}",
                    outcomes_dir.display(),
                    target_tuple
                );
            }

            builder.info(&format!("Copying {} to {}", src.display(), out.display()));
            builder.create_dir(out.parent().unwrap());
            builder.copy_link(&src, &out, FileType::Regular);
        }
    }
}
