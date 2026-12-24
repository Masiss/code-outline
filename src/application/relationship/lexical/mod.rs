mod analyzer;
mod imports;
mod syntax;
mod token;

pub(super) use analyzer::{RawHint, analyze};
pub(in crate::application::relationship) use syntax::parameter_shape;
