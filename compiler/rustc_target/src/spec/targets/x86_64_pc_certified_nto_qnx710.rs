use crate::spec::{PanicStrategy, Target};

pub(crate) fn target() -> Target {
    let mut target = super::x86_64_pc_nto_qnx710::target();
    target.metadata.description =
        Some("x86 64-bit QNX SDP 7.1 (certified) with io-pkt network stack".into());
    target.options.panic_strategy = PanicStrategy::Abort;
    target
}
