//! rakia-core — the heart of the firmament
//!
//! Manifest parser, constellation builder, and build planning.
//! This crate knows how to discover manifests, construct the build DAG,
//! and determine what needs building given a set of changed paths.

pub mod generated_types;
pub mod manifest;
pub mod discover;
pub mod constellation;
pub mod build_plan;
pub mod schema;
