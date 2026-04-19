//! rakia-brit — change detection and baseline refs via brit/gix.
//!
//! Bridges the git object store into rakia's build planning.
//! No `git` CLI shell-outs — all operations through gix.

pub mod baselines;
pub mod changes;
