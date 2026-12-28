mod r#const;
mod r#fn;
mod r#impl;
mod r#struct;

pub use r#struct::SerWindow;

pub(crate) use {r#const::*, r#fn::*, r#struct::SerSpec};

use super::*;
