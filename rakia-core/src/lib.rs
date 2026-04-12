//! rakia-core — the heart of the firmament
//!
//! Manifest parser, DAG builder, content hasher, and the `BuildSchema` trait.
//! This crate knows how to walk a dependency graph and determine what needs
//! building. It does NOT know how to execute builds — that's `rakia-executor`
//! (local) or `rakia-peer` (distributed). Git integration lives in
//! `rakia-brit` — change detection and baseline refs via brit/gix.

pub mod manifest;
pub mod graph;
pub mod hash;
pub mod schema;
