//! `read-it` turns a PDF paper into markdown and a narrated MP3.
//!
//! @ref LLP 0000#architecture — the CLI entrypoint calls the models and saves what they return

#![forbid(unsafe_code)]
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]

pub mod cli;
pub mod config;
pub mod context;
pub mod error;
pub mod limits;
pub mod settings;
pub mod terminal;
