//! Read local git history and compute a developer's year in review.
//!
//! This crate does no visual I/O. The pipeline is:
//! [`discover::find_repos`] → [`scan::scan`] → [`metrics::compute`] →
//! [`privacy`] → a renderer.

pub mod archetype;
pub mod date;
pub mod demo;
pub mod discover;
pub mod lang;
pub mod metrics;
pub mod model;
pub mod period;
pub mod privacy;
pub mod scan;
pub mod slides;
pub mod team;
pub mod text;
pub mod versus;

#[cfg(test)]
mod testing;

pub use date::Date;
pub use model::Wrapped;
pub use period::Period;
pub use slides::SlideKind;
