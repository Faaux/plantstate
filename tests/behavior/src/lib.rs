//! Tests of `plantstate` which are not ported from Boost.MSM, those are in `tests/boost_msm`.
#![cfg(test)]
#![allow(
    clippy::module_inception,
    reason = "the module of a test, and the generated one in it, have the name of the diagram"
)]

pub mod callbacks;
pub mod exit_on_drop;
pub mod flags;
pub mod generated_names;
pub mod user_names;
