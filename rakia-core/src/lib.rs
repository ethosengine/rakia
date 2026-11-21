//! rakia-core — the heart of the firmament
//!
//! Manifest parser, constellation builder, and build planning.
//! This crate knows how to discover manifests, construct the build DAG,
//! and determine what needs building given a set of changed paths.

pub mod build_plan;
pub mod constellation;
pub mod discover;
pub mod generated_types;
pub mod inputs;
pub mod manifest;
pub mod schema;
