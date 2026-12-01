//! Pure browser logic: address resolution, viewport geometry and, in later
//! milestones, tab and sleeping-policy state.
//!
//! This crate has no GUI, filesystem, network or platform dependencies, so it
//! stays testable on every runner.

pub mod address;
pub mod layout;
