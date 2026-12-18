// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: The Ferrocene Developers

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Eq, PartialEq, serde_derive::Deserialize, serde_derive::Serialize)]
pub struct SymbolReport {
    pub symbols: Vec<Function>,
    /// The code that each `#[ferrocene::annotation]` applies to, by file.
    pub annotations: BTreeMap<String, BTreeSet<AnnotationSpan>>,
}

impl SymbolReport {
    pub fn add_annotation(&mut self, filename: String, span: AnnotationSpan) {
        self.annotations.entry(filename).or_default().insert(span);
    }

    pub fn new() -> Self {
        Self { symbols: Vec::new(), annotations: BTreeMap::new() }
    }

    pub fn to_qualified_fn_list(&self) -> Vec<String> {
        let mut a = self.symbols.iter().map(|f| f.qualified_name.clone()).collect::<Vec<_>>();
        a.sort_unstable();
        a
    }
}

#[derive(Clone, Debug, Eq, PartialEq, serde_derive::Deserialize, serde_derive::Serialize)]
pub struct Function {
    /// The fully qualified path to the function, for example:
    /// - `core::ptr::copy`
    /// - `core::cmp::impls::<impl core::cmp::PartialEq for u8>::eq`
    /// - `core::convert::num::ptr_try_from_impls::<impl core::convert::TryFrom<u128> for usize>::try_from`
    pub qualified_name: String,
    pub filename: String,
    pub start_line: usize,
    pub end_line: usize,
    pub linkage_name: String,
}

/// Where the code that an annotation applies to is in its file.
///
/// Lines and columns are 1-based, and columns are in bytes. `end_col` is the column just past the
/// last byte. This is how `rustc` describes coverage regions, so the two can be compared directly.
#[derive(
    Clone,
    Copy,
    Debug,
    Eq,
    Ord,
    PartialEq,
    PartialOrd,
    serde_derive::Deserialize,
    serde_derive::Serialize
)]
pub struct AnnotationSpan {
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
}
