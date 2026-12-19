//! Hybrid direct-base / fused-recipe compact kernel.
//!
//! Base action cells (error, shift, accept, conflict, and single reductions)
//! fit in 32 bits and are stored directly in the row-major grid, so common
//! lookups are a single table load with no dictionary indirection. Cells that
//! start a fused reduction chain need up to 64 bits; the grid stores their kind
//! plus a compact recipe ID and the full instruction is fetched from a small
//! deduplicated recipe pool. This preserves sparse storage below the dense
//! action matrix while avoiding the directory-dependent load on base cells.
//!
//! The recognition-only parser retains its existing reference fallback contract.
//! Semantic CoreTree execution decodes cells separately and consumes operations
//! in place; error/conflict/unsupported cells fall through before applying work.

const FUSED_SHIFT: u32 = 10;
const FUSED_DYN: u32 = 11;
const FUSED_STEP_SHIFT: u32 = 12;
const FUSED_STEP_DYN: u32 = 13;
const FUSED_PREFIX_SHIFT: u32 = 14;
const FUSED_PREFIX_DYN: u32 = 15;
const KIND_MASK: u64 = 0xF;
const RHS_SHIFT: u32 = 4;
const RHS_MASK: u64 = 0xF;
const ARG_SHIFT: u32 = 8;
const ARG_MASK: u64 = 0xFFF;
const PROD_SHIFT: u32 = 20;
const INLINE_STACK: usize = 512;
const MAX_FUSED_CHAIN: usize = 4;
const MAX_SEMANTIC_OPERATIONS: usize = MAX_FUSED_CHAIN + 1;

use crate::engine::grammar::StateId;
use crate::engine::grammar::lr::Action;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FusedOperation {
    pub(crate) action: Action,
    pub(crate) constant_goto: Option<StateId>,
}

/// Cursor over one fused semantic cell. The cell bits and the resolved prefix
/// target are retained; each logical action decodes the next operation without
/// copying a fixed-size operation array through the parser stack.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PendingSemanticCell {
    cell: u64,
    prefix_target: u32,
    next: u8,
    total: u8,
}

impl PendingSemanticCell {
    pub(crate) fn new(cell: u64, prefix_target: u32, next: u8, total: u8) -> Self {
        Self {
            cell,
            prefix_target,
            next,
            total,
        }
    }

    pub(crate) fn next_index(&self) -> u8 {
        self.next
    }

    pub(crate) fn has_pending(&self) -> bool {
        self.next < self.total
    }

    pub(crate) fn total(&self) -> usize {
        usize::from(self.total)
    }

    pub(crate) fn advance(&mut self) {
        self.next = self.next.saturating_add(1);
    }

    pub(crate) fn cell(&self) -> u64 {
        self.cell
    }

    pub(crate) fn prefix_target(&self) -> u32 {
        self.prefix_target
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FusedSemanticDispatch {
    Single(FusedOperation),
    Batch {
        first: FusedOperation,
        pending: PendingSemanticCell,
    },
}

#[derive(Clone, Debug)]
pub struct FusedTables {
    /// Dense row-major grid of 32-bit base action cells. Fused cells store the
    /// fused kind in the low four bits and a 28-bit recipe index above them.
    cells: Vec<u32>,
    /// Deduplicated 64-bit recipes referenced by fused grid tags.
    fused_recipes: Vec<u64>,
    row_stride: u32,
    goto_cols: Vec<u16>,
    goto_stride: u32,
    structure_valid: bool,
    supported: bool,
    fused_cells: usize,
    unique_cells: usize,
    table_digest: u64,
}

/// Recognition tables plus semantic-only constant-GOTO proofs. Keeping this
/// wrapper separate leaves recognition-only `FusedTables` free of semantic
/// metadata and stack-value machinery.
#[derive(Clone, Debug)]
pub struct FusedSemanticTables {
    pub(crate) tables: FusedTables,
    pub(crate) constant_targets: Vec<u32>,
    #[cfg(feature = "grammar-dev")]
    transparent_tail_cache: bool,
}

impl FusedSemanticTables {
    #[must_use]
    pub fn build(table: &crate::engine::grammar::lr::ParseTable) -> Self {
        let (tables, constant_targets) = FusedTables::build_with_constants(table);
        Self {
            tables,
            constant_targets,
            #[cfg(feature = "grammar-dev")]
            transparent_tail_cache: true,
        }
    }

    #[must_use]
    pub fn structure_valid(&self) -> bool {
        self.tables.structure_valid()
    }

    #[must_use]
    pub fn supported(&self) -> bool {
        self.tables.supported()
    }

    #[inline]
    pub(crate) fn transparent_tail_cache_enabled(&self) -> bool {
        #[cfg(feature = "grammar-dev")]
        {
            self.transparent_tail_cache
        }
        #[cfg(not(feature = "grammar-dev"))]
        {
            true
        }
    }

    /// Diagnostic A/B copy with the bounded transparent-tail cache disabled.
    #[cfg(feature = "grammar-dev")]
    #[must_use]
    pub fn without_transparent_tail_cache(&self) -> Self {
        let mut copy = self.clone();
        copy.transparent_tail_cache = false;
        copy
    }

    /// Heap capacity retained by the fused cells, GOTO columns, and semantic
    /// constant-target proofs. Excludes allocator metadata and struct headers.
    #[must_use]
    pub fn storage_bytes(&self) -> usize {
        self.tables.storage_bytes() + self.constant_targets.capacity() * std::mem::size_of::<u32>()
    }
}

mod build;
mod kernel;
mod semantic_program;
mod tables;
pub use kernel::parse_lr_fused;
