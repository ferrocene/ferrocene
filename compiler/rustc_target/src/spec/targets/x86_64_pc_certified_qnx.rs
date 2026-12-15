use crate::spec::{PanicStrategy, Target};

pub(crate) fn target() -> Target {
    let mut target = super::x86_64_pc_qnx::target();
    target.metadata.description = Some("x86 64-bit QNX SDP 8.0+ (panic=abort)".into());
    target.options.panic_strategy = PanicStrategy::Abort;
    target
}
