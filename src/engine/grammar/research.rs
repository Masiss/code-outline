//! Archived research and qualification APIs.
//!
//! These modules back reproducible E1 qualification evidence, differential
//! checks against the canonical CoreTree reference, and historical receipts.
//! They are not part of the supported runtime surface; generated frontends
//! and production semantic execution use the canonical paths only.

pub mod closure {
    pub use crate::engine::grammar::closure::*;
}

pub mod e1_models {
    pub use crate::engine::grammar::e1_models::*;
}

pub mod e1_procedural {
    pub use crate::engine::grammar::e1_procedural::*;
}

pub mod runtime {
    pub use crate::engine::grammar::runtime::compact::*;
    pub use crate::engine::grammar::runtime::compact_fused::*;
    pub use crate::engine::grammar::runtime::contract::*;
    pub use crate::engine::grammar::runtime::kernel::*;
    pub use crate::engine::grammar::runtime::*;

    pub mod compact {
        pub use crate::engine::grammar::runtime::compact::*;
    }

    pub mod compact_fused {
        pub use crate::engine::grammar::runtime::compact_fused::*;
    }

    pub mod contract {
        pub use crate::engine::grammar::runtime::contract::*;
    }

    pub mod kernel {
        pub use crate::engine::grammar::runtime::kernel::*;
    }
}
