//! The functions of the Pico SDK, made by bindgen.
#![expect(
    clippy::all,
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    clippy::indexing_slicing,
    clippy::pedantic,
    clippy::undocumented_unsafe_blocks,
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    reason = "generated from C headers"
)]

include!(concat!(env!("OUT_DIR"), "/sdk.rs"));
