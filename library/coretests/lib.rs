// Ferrocene addition: coverage tests require panic=abort, we don't certify panic=unwind.
#[cfg(all(ferrocene_coverage, not(panic = "abort")))]
compile_error!("only -Cpanic=abort is certified");
