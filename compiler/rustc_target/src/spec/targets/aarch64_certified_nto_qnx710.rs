use crate::spec::{PanicStrategy, Target};

pub(crate) fn target() -> Target {
    let mut target = super::aarch64_unknown_nto_qnx710::target();
    target.metadata.description =
        Some("ARM64 QNX SDP 7.1 (certified) with io-pkt network stack".into());
    target.options.panic_strategy = PanicStrategy::Abort;
    target
}
