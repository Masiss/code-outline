//! Experimental state-stack strategies for runtime qualification benchmarks.

use super::StateId;

/// Experimental state-stack strategy used to benchmark Vec reservation against
/// a small inline stack before any production stack-layout decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StackStrategy {
    VecReserved32,
    VecReserved256,
    Inline64,
}

impl StackStrategy {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::VecReserved32 => "vec_reserved_32",
            Self::VecReserved256 => "vec_reserved_256",
            Self::Inline64 => "inline_64_overflow",
        }
    }
}

pub(super) trait StateStack: Sized {
    fn new(capacity: usize) -> Self;
    fn len(&self) -> usize;
    fn push(&mut self, state: StateId);
    fn truncate(&mut self, len: usize);
    fn last(&self) -> Option<StateId>;
    fn replace_last(&mut self, state: StateId);
    fn state_at(&self, index: usize) -> Option<StateId>;
    fn to_vec(&self) -> Vec<StateId>;
}

pub(super) struct VecStateStack {
    inner: Vec<StateId>,
}

impl StateStack for VecStateStack {
    fn new(capacity: usize) -> Self {
        let mut inner = Vec::with_capacity(capacity);
        inner.push(0);
        Self { inner }
    }

    fn len(&self) -> usize {
        self.inner.len()
    }

    fn push(&mut self, state: StateId) {
        self.inner.push(state);
    }

    fn truncate(&mut self, len: usize) {
        self.inner.truncate(len);
    }

    fn last(&self) -> Option<StateId> {
        self.inner.last().copied()
    }

    fn replace_last(&mut self, state: StateId) {
        if let Some(last) = self.inner.last_mut() {
            *last = state;
        }
    }

    fn state_at(&self, index: usize) -> Option<StateId> {
        self.inner.get(index).copied()
    }

    fn to_vec(&self) -> Vec<StateId> {
        self.inner.clone()
    }
}

const INLINE_STATE_CAPACITY: usize = 64;

pub(super) struct InlineStateStack {
    inline: [StateId; INLINE_STATE_CAPACITY],
    len: usize,
    overflow: Vec<StateId>,
}

impl StateStack for InlineStateStack {
    fn new(_capacity: usize) -> Self {
        let mut inline = [0; INLINE_STATE_CAPACITY];
        inline[0] = 0;
        Self {
            inline,
            len: 1,
            overflow: Vec::new(),
        }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn push(&mut self, state: StateId) {
        if self.len < INLINE_STATE_CAPACITY {
            self.inline[self.len] = state;
        } else {
            self.overflow.push(state);
        }
        self.len += 1;
    }

    fn truncate(&mut self, len: usize) {
        if len >= self.len {
            return;
        }
        if len >= INLINE_STATE_CAPACITY {
            self.overflow.truncate(len - INLINE_STATE_CAPACITY);
        } else {
            self.overflow.clear();
        }
        self.len = len;
    }

    fn last(&self) -> Option<StateId> {
        if self.len == 0 {
            None
        } else if self.len <= INLINE_STATE_CAPACITY {
            Some(self.inline[self.len - 1])
        } else {
            self.overflow
                .get(self.len - INLINE_STATE_CAPACITY - 1)
                .copied()
        }
    }

    fn replace_last(&mut self, state: StateId) {
        if self.len == 0 {
            return;
        }
        if self.len <= INLINE_STATE_CAPACITY {
            self.inline[self.len - 1] = state;
        } else if let Some(last) = self.overflow.last_mut() {
            *last = state;
        }
    }

    fn state_at(&self, index: usize) -> Option<StateId> {
        if index >= self.len {
            None
        } else if index < INLINE_STATE_CAPACITY {
            Some(self.inline[index])
        } else {
            self.overflow.get(index - INLINE_STATE_CAPACITY).copied()
        }
    }

    fn to_vec(&self) -> Vec<StateId> {
        let inline_len = self.len.min(INLINE_STATE_CAPACITY);
        let mut out = Vec::with_capacity(self.len);
        out.extend_from_slice(&self.inline[..inline_len]);
        out.extend_from_slice(&self.overflow[..self.len.saturating_sub(INLINE_STATE_CAPACITY)]);
        out
    }
}

/// Cached/deferred-top state stack: all frames below the top are committed in
/// `committed`, while the authoritative top state lives in `top` until it
/// must become persistent or a boundary snapshot is requested. It implements
/// the same logical `StateStack` contract as materialized stacks.
pub(super) struct DeferredTopStack {
    committed: Vec<StateId>,
    top: StateId,
}

impl StateStack for DeferredTopStack {
    fn new(capacity: usize) -> Self {
        Self {
            committed: Vec::with_capacity(capacity.max(1)),
            top: 0,
        }
    }

    fn len(&self) -> usize {
        self.committed.len() + 1
    }

    fn push(&mut self, state: StateId) {
        self.committed.push(self.top);
        self.top = state;
    }

    fn truncate(&mut self, len: usize) {
        let old_len = self.len();
        if len >= old_len {
            return;
        }
        if len == 0 {
            self.committed.clear();
            self.top = 0;
            return;
        }
        if len == old_len - 1 {
            if let Some(previous) = self.committed.pop() {
                self.top = previous;
            }
            return;
        }
        self.committed.truncate(len);
        if let Some(previous) = self.committed.pop() {
            self.top = previous;
        }
    }

    fn last(&self) -> Option<StateId> {
        Some(self.top)
    }

    fn replace_last(&mut self, state: StateId) {
        self.top = state;
    }

    fn state_at(&self, index: usize) -> Option<StateId> {
        let len = self.len();
        if index >= len {
            return None;
        }
        if index == len - 1 {
            Some(self.top)
        } else {
            self.committed.get(index).copied()
        }
    }

    fn to_vec(&self) -> Vec<StateId> {
        let mut frames = Vec::with_capacity(self.len());
        frames.extend_from_slice(&self.committed);
        frames.push(self.top);
        frames
    }
}
