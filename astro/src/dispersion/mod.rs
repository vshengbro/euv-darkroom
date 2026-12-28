mod r#const;
mod r#fn;
mod r#struct;

pub(crate) use r#fn::measure_rgb;
pub(crate) use {r#const::*, r#struct::*};

use super::*;
