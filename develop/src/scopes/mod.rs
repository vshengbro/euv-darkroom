mod r#const;
mod r#fn;
mod r#impl;
mod r#struct;

pub use r#struct::ImageScopes;

pub(crate) use {r#const::*, r#fn::*, r#struct::ScopeAccum};

use super::*;
