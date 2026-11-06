//! Asset path-confinement integration test target.
//!
//! Pulls in the test modules that live under `tests/assets/` so cargo
//! discovers and runs them as a single integration-test target.

#[path = "assets/confinement.rs"]
mod confinement;
#[path = "assets/loader.rs"]
mod loader;
