//! Semantic decoder for the fused compact action-cell representation.

use super::super::compact::{
    KIND_ACCEPT, KIND_CONFLICT, KIND_ERROR, KIND_R0_CONST, KIND_R0_DYN, KIND_R1_CONST, KIND_R1_DYN,
    KIND_RN_CONST, KIND_RN_DYN, KIND_SHIFT,
};
use super::{
    ARG_SHIFT, FUSED_DYN, FUSED_PREFIX_DYN, FUSED_PREFIX_SHIFT, FUSED_SHIFT, FUSED_STEP_DYN,
    FUSED_STEP_SHIFT, FusedOperation, FusedSemanticDispatch, FusedSemanticTables, KIND_MASK,
    MAX_SEMANTIC_OPERATIONS, PROD_SHIFT, PendingSemanticCell,
};
use crate::engine::grammar::lr::{Action, NO_GOTO, ParseTable};

impl FusedSemanticTables {
    /// Decode one compact cell into either a direct operation or the first
    /// operation plus a compact cursor for the rest of a fused chain. The whole
    /// chain is validated before the first operation is applied so an
    /// unsupported cell always falls through to the reference table atomically.
    #[inline]
    pub(crate) fn semantic_dispatch(
        &self,
        table: &ParseTable,
        state: u32,
        terminal: u16,
    ) -> Option<FusedSemanticDispatch> {
        if !self.tables.supported
            || !self.tables.matches_table(table)
            || state >= table.state_count
            || terminal >= table.terminal_count
        {
            return None;
        }
        let cell = self.tables.cell_at(state, terminal);
        let kind = (cell & KIND_MASK) as u32;
        let direct = match kind {
            KIND_ERROR | KIND_CONFLICT => return None,
            KIND_SHIFT => Some(operation(
                Action::Shift(((cell >> ARG_SHIFT) & 0xFFF) as u32),
                None,
            )),
            KIND_ACCEPT => Some(operation(Action::Accept, None)),
            KIND_R0_CONST | KIND_R1_CONST | KIND_RN_CONST => Some(operation(
                Action::Reduce(((cell >> PROD_SHIFT) & 0xFFF) as u32),
                Some(((cell >> ARG_SHIFT) & 0xFFF) as u32),
            )),
            KIND_R0_DYN | KIND_R1_DYN | KIND_RN_DYN => Some(operation(
                Action::Reduce(((cell >> PROD_SHIFT) & 0xFFF) as u32),
                None,
            )),
            FUSED_SHIFT | FUSED_DYN | FUSED_STEP_SHIFT | FUSED_STEP_DYN | FUSED_PREFIX_SHIFT
            | FUSED_PREFIX_DYN => None,
            _ => return None,
        };
        if let Some(operation) = direct {
            return Some(FusedSemanticDispatch::Single(operation));
        }
        let (prefix_target, total) = match kind {
            FUSED_SHIFT | FUSED_DYN => {
                let count = (((cell >> 28) & 0xF) as usize) + 1;
                let total = count + 1;
                if total > MAX_SEMANTIC_OPERATIONS {
                    return None;
                }
                for index in 0..count {
                    let production = ((cell >> (32 + 8 * index)) & 0xFF) as u32;
                    let target = *self.constant_targets.get(production as usize)?;
                    if target == NO_GOTO {
                        return None;
                    }
                }
                (0, total)
            }
            FUSED_STEP_SHIFT => (0, 2),
            FUSED_STEP_DYN => {
                let production = ((cell >> PROD_SHIFT) & 0xFF) as u32;
                (self.prefix_target(table, state, production)?, 2)
            }
            FUSED_PREFIX_SHIFT | FUSED_PREFIX_DYN => {
                let prefix_production = ((cell >> PROD_SHIFT) & 0xFF) as u32;
                let prefix_target = self.prefix_target(table, state, prefix_production)?;
                let count = (((cell >> 40) & 0x3) as usize) + 1;
                let total = count + 2;
                if total > MAX_SEMANTIC_OPERATIONS {
                    return None;
                }
                for index in 0..count {
                    let production = ((cell >> (42 + 8 * index)) & 0xFF) as u32;
                    let target = *self.constant_targets.get(production as usize)?;
                    if target == NO_GOTO {
                        return None;
                    }
                }
                (prefix_target, total)
            }
            _ => return None,
        };
        let first = self.operation_at(cell, kind, 0, prefix_target)?;
        let pending = PendingSemanticCell::new(cell, prefix_target, 1, total as u8);
        Some(FusedSemanticDispatch::Batch { first, pending })
    }

    /// Decode and advance one operation of an already validated fused cell.
    #[inline]
    pub(crate) fn next_pending_operation(
        &self,
        cursor: &mut PendingSemanticCell,
    ) -> Option<FusedOperation> {
        if !cursor.has_pending() {
            return None;
        }
        let cell = cursor.cell();
        let kind = (cell & KIND_MASK) as u32;
        let operation =
            self.operation_at(cell, kind, cursor.next_index(), cursor.prefix_target())?;
        cursor.advance();
        Some(operation)
    }

    #[inline]
    fn operation_at(
        &self,
        cell: u64,
        kind: u32,
        index: u8,
        prefix_target: u32,
    ) -> Option<FusedOperation> {
        match kind {
            FUSED_SHIFT => {
                let count = (((cell >> 28) & 0xF) as usize) + 1;
                if usize::from(index) < count {
                    let production = ((cell >> (32 + 8 * usize::from(index))) & 0xFF) as u32;
                    let target = *self.constant_targets.get(production as usize)?;
                    (target != NO_GOTO).then(|| operation(Action::Reduce(production), Some(target)))
                } else if usize::from(index) == count {
                    Some(operation(Action::Shift(((cell >> 4) & 0xFFF) as u32), None))
                } else {
                    None
                }
            }
            FUSED_DYN => {
                let count = (((cell >> 28) & 0xF) as usize) + 1;
                if usize::from(index) < count {
                    let production = ((cell >> (32 + 8 * usize::from(index))) & 0xFF) as u32;
                    let target = *self.constant_targets.get(production as usize)?;
                    (target != NO_GOTO).then(|| operation(Action::Reduce(production), Some(target)))
                } else if usize::from(index) == count {
                    Some(operation(
                        Action::Reduce(((cell >> 20) & 0xFF) as u32),
                        None,
                    ))
                } else {
                    None
                }
            }
            FUSED_STEP_SHIFT if index == 0 => Some(operation(
                Action::Reduce(((cell >> PROD_SHIFT) & 0xFF) as u32),
                Some(((cell >> ARG_SHIFT) & 0xFFF) as u32),
            )),
            FUSED_STEP_SHIFT if index == 1 => Some(operation(
                Action::Shift(((cell >> 28) & 0xFFF) as u32),
                None,
            )),
            FUSED_STEP_DYN if index == 0 => Some(operation(
                Action::Reduce(((cell >> PROD_SHIFT) & 0xFF) as u32),
                Some(prefix_target),
            )),
            FUSED_STEP_DYN if index == 1 => Some(operation(
                Action::Reduce(((cell >> 32) & 0xFF) as u32),
                None,
            )),
            FUSED_PREFIX_SHIFT | FUSED_PREFIX_DYN => {
                let count = (((cell >> 40) & 0x3) as usize) + 1;
                if index == 0 {
                    Some(operation(
                        Action::Reduce(((cell >> PROD_SHIFT) & 0xFF) as u32),
                        Some(prefix_target),
                    ))
                } else if usize::from(index) <= count {
                    let chain_index = usize::from(index) - 1;
                    let production = ((cell >> (42 + 8 * chain_index)) & 0xFF) as u32;
                    let target = *self.constant_targets.get(production as usize)?;
                    (target != NO_GOTO).then(|| operation(Action::Reduce(production), Some(target)))
                } else if usize::from(index) == count + 1 {
                    if kind == FUSED_PREFIX_SHIFT {
                        Some(operation(
                            Action::Shift(((cell >> 28) & 0xFFF) as u32),
                            None,
                        ))
                    } else {
                        Some(operation(
                            Action::Reduce(((cell >> 32) & 0xFF) as u32),
                            None,
                        ))
                    }
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn prefix_target(&self, table: &ParseTable, state: u32, production: u32) -> Option<u32> {
        if let Some(&target) = self.constant_targets.get(production as usize)
            && target != NO_GOTO
        {
            return Some(target);
        }
        if table.production_rhs_len.get(production as usize).copied() != Some(0) {
            return None;
        }
        let lhs = *table.production_lhs.get(production as usize)? as usize;
        let nonterminals = table.nonterminal_count as usize;
        let target = *table.gotos.get(state as usize * nonterminals + lhs)?;
        (target != NO_GOTO).then_some(target)
    }
}

fn operation(action: Action, constant_goto: Option<u32>) -> FusedOperation {
    FusedOperation {
        action,
        constant_goto,
    }
}
