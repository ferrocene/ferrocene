use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use build_helper::symbol_report::{Function, SymbolReport};

use crate::{
    Annotation, FunctionCoverage, FunctionRecords, ShowCommand, Span, SymbolLocation,
    absolute_source_path, assign_records, normalize_name, regions_by_location,
};

/// When a macro is defined in `core` but is used in `alloc` the resulting
/// expanded items will have their paths in debuginfo in a form like this:
///
/// `/rustc/<sha>/library/core/src/ub_checks.rs`.
///
/// For coverage we need to convert these paths to relative.
fn remap_filename(filename: PathBuf, path_remapping: Option<&str>) -> PathBuf {
    let Some(path_remapping) = path_remapping else { return filename };
    let Some((source, _dest)) = path_remapping.split_once(',') else { return filename };
    match filename.strip_prefix(source) {
        Ok(rest) => rest.to_path_buf(),
        Err(_) => filename,
    }
}

pub fn coverage(
    cmd: &ShowCommand,
    path_remapping: Option<&str>,
    records: &FunctionRecords,
) -> Result<Vec<FunctionCoverage>> {
    let SymbolReport { symbols, annotations }: SymbolReport = serde_json::from_reader(
        File::open(&cmd.symbol_report)
            .context(format!("failed to open symbol file {}", cmd.symbol_report.display()))?,
    )?;
    let mut coverage = vec![];

    let mut annotations = annotations
        .into_iter()
        .map(|(filename, annotations)| {
            (
                filename,
                annotations
                    .into_iter()
                    .map(|span| Annotation { span, unused: true })
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let paths = symbols
        .iter()
        .map(|function| {
            let filename = remap_filename(function.filename.clone().into(), path_remapping);
            absolute_source_path(&cmd.ferrocene, &filename)
        })
        .collect::<Result<Vec<_>>>()?;
    let names: Vec<String> = symbols
        .iter()
        .map(|function| match function.linkage_name.as_str() {
            "" => String::new(),
            linkage_name => normalize_name(linkage_name),
        })
        .collect();
    let locations: Vec<SymbolLocation<'_>> = symbols
        .iter()
        .zip(&paths)
        .zip(&names)
        .map(|((function, path), name)| SymbolLocation {
            path,
            start_line: function.start_line,
            end_line: function.end_line,
            name,
        })
        .collect();
    let assigned = assign_records(&locations, &records.records);
    let profiled_files: HashSet<&Path> = records
        .records
        .iter()
        .flat_map(|record| &record.regions)
        .map(|region| region.path.as_path())
        .collect();

    for (function, own) in symbols.into_iter().zip(assigned) {
        let Function { qualified_name, filename, start_line, end_line, linkage_name: _ } = function;
        let own_region_infos = regions_by_location(own.iter().map(|&i| &records.records[i]));
        let annotations = annotations.get_mut(&filename);
        let span = Span {
            filename: remap_filename(filename.into(), path_remapping),
            start_line,
            end_line,
        };
        coverage.push(super::get_coverage(
            span,
            &cmd.ferrocene,
            qualified_name,
            annotations,
            &profiled_files,
            &own_region_infos,
        )?);
    }

    let mut saw_unused = false;
    for (filename, annotations) in annotations {
        for Annotation { span, unused } in annotations {
            if unused {
                eprintln!("Unused annotation in {filename}:{}:{}", span.start_line, span.start_col);
            }
            saw_unused |= unused;
        }
    }

    if saw_unused {
        bail!("saw 1 or more unused annotations");
    }

    Ok(coverage)
}
