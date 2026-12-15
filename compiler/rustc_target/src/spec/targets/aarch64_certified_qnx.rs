use crate::spec::{PanicStrategy, Target};

pub(crate) fn target() -> Target {
    let mut target = super::aarch64_unknown_qnx::target();
    target.metadata.description = Some("ARM64 QNX SDP 8.0+ (panic=abort)".into());
    target.options.panic_strategy = PanicStrategy::Abort;
    target
}
