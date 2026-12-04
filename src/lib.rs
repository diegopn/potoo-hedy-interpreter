//! Host-driven interpreter for the documented 16-level Hedy language profile.

mod implementation {
    use std::collections::HashMap;
    use std::fmt;

    include!("implementation/model.rs");
    include!("implementation/syntax/parser.rs");
    include!("implementation/syntax/expression.rs");
    include!("implementation/syntax/legacy.rs");
    include!("implementation/runtime.rs");
}

pub use implementation::*;
