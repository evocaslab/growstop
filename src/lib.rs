//! `growstop`: refuse new logic in scripts that should be split or ported.
//!
//! A change is compared with the branch it lands on. Three rules read the difference:
//!
//! - [`rules::Rule::NewKept`]: a new script that is a kept tool (it keeps state, a timer or a gate runs it, others
//!   call it, it has tests) is refused; so is glue that turned into one.
//! - [`rules::Rule::NewLogic`]: new logic in a script past the line limit is refused, also when the file did not get
//!   longer. A small fix, a short call and moved code pass.
//! - [`rules::Rule::Size`]: a file past its limit may only shrink.
//!
//! The configuration, exceptions included, is read from the target branch: a change cannot excuse itself. While the
//! target has no `growstop.toml`, the checkout's file is read.

pub mod config;
pub mod git;
pub mod kept;
pub mod logic;
pub mod rules;

/// Why a check could not be done. It is never a pass.
#[derive(Debug)]
pub struct Error(String);

impl Error {
    /// Make an error from its message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// The result of a step that can fail to give an answer.
pub type Result<T> = std::result::Result<T, Error>;
