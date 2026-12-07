//! Read local git history and compute a developer's year in review.
//!
//! This crate does no visual I/O. The pipeline is:
//! [`discover::find_repos`] → [`scan::scan`] → [`metrics::compute`] →
//! [`privacy`] → a renderer.

pub mod date;
pub mod discover;
pub mod lang;
pub mod model;
pub mod scan;
pub mod text;

pub use date::Date;
pub use model::Wrapped;
