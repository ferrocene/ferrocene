// tidy-alphabetical-start
#![feature(ascii_char)]
#![feature(ascii_char_variants)]
#![feature(bound_as_ref)]
#![feature(bound_copied)]
#![feature(byte_str)]
#![feature(c_void_variant)]
#![feature(cfg_target_has_atomic)]
#![feature(char_internals)]
#![feature(char_unassigned_private_use)]
#![feature(const_raw_ptr_comparison)]
#![feature(control_flow_into_value)]
#![feature(core_intrinsics)]
#![feature(core_intrinsics_fallbacks)]
#![feature(core_private_bignum)]
#![feature(duration_constructors)]
#![feature(duration_millis_float)]
#![feature(exact_size_is_empty)]
#![feature(ferrocene_test)]
#![feature(flt2dec)]
#![feature(fmt_internals)]
#![feature(formatting_options)]
#![feature(hasher_prefixfree_extras)]
#![feature(iter_advance_by)]
#![feature(maybe_dangling)]
#![feature(maybe_uninit_as_bytes)]
#![feature(min_specialization)]
#![feature(num_internals)]
#![feature(numfmt)]
#![feature(option_reduce)]
#![feature(pattern)]
#![feature(pattern_type_range_trait)]
#![feature(pattern_types)]
#![feature(ptr_metadata)]
#![feature(range_into_bounds)]
#![feature(slice_index_methods)]
#![feature(slice_iter_mut_as_mut_slice)]
#![feature(step_trait)]
#![feature(str_as_str)]
#![feature(str_from_raw_parts)]
#![feature(str_internals)]
#![feature(strict_provenance_lints)]
#![feature(sync_unsafe_cell)]
#![feature(temporary_niche_types)]
#![feature(trusted_step)]
// tidy-alphabetical-end
#![allow(internal_features)]
#![deny(implicit_provenance_casts)]
#![deny(unsafe_op_in_unsafe_fn)]

#[path = "ferrocene/mod.rs"]
mod ferrocene;

#[test]
#[cfg(ferrocene_facade_secretsauce)]
fn check_that_qemu_cpu_was_set() {
    let qemu_cpu = std::env::var("QEMU_CPU").expect("QEMU_CPU env var was not set");
    if cfg!(target_arch = "aarch64") {
        if cfg!(target_feature = "ras") {
            // this target feature indicates that this is the aarch64v8r-unknown-* target
            // in QEMU 8.2.2, this is the CPU closest to the Armv8-R AArch64 ISA as
            // it implements the Armv8.4-A extensions
            assert_eq!("neoverse-v1", qemu_cpu);
        } else {
            assert_eq!("cortex-a53", qemu_cpu);
        }
    } else if cfg!(target_arch = "arm") {
        if cfg!(target_feature = "mclass") {
            if cfg!(target_feature = "v8m.main") {
                assert_eq!("cortex-m33", qemu_cpu);
            } else {
                assert_eq!("cortex-m4", qemu_cpu);
            }
        } else if cfg!(target_feature = "rclass") {
            assert_eq!("cortex-r5f", qemu_cpu);
        } else {
            panic!("extend this logic")
        }
    } else {
        panic!("extend this logic")
    }
}
