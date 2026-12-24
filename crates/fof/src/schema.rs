//! JSON Schema export of the typed spec, generated from the same declaration the grammar uses.
//! Behind the `schema` feature so the core crate carries no JSON dependency.

use crate::spec::Spec;
use crate::state::ReaderState;

/// The JSON Schema of [`Spec`].
pub fn spec_schema() -> schemars::Schema {
    schemars::schema_for!(Spec)
}

/// The JSON Schema of [`ReaderState`].
pub fn state_schema() -> schemars::Schema {
    schemars::schema_for!(ReaderState)
}
