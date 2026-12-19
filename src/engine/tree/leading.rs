//! Leading-trivia prefix storage for green nodes.

use super::*;

pub(crate) enum Leading {
    None,
    One(GreenChild),
    Many(Vec<GreenChild>),
}

impl Leading {
    pub(crate) fn is_empty(&self) -> bool {
        matches!(self, Self::None)
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            Self::None => 0,
            Self::One(_) => 1,
            Self::Many(items) => items.len(),
        }
    }

    pub(crate) fn push(&mut self, item: GreenChild) {
        match self {
            Self::None => *self = Self::One(item),
            Self::One(_) => {
                let previous = std::mem::replace(self, Self::None);
                let mut items = Vec::with_capacity(2);
                if let Self::One(first) = previous {
                    items.push(first);
                }
                items.push(item);
                *self = Self::Many(items);
            }
            Self::Many(items) => items.push(item),
        }
    }

    pub(super) fn append(&mut self, other: Self) {
        match other {
            Self::None => {}
            Self::One(item) => self.push(item),
            Self::Many(items) => {
                if self.is_empty() {
                    *self = Self::Many(items);
                } else {
                    for item in items {
                        self.push(item);
                    }
                }
            }
        }
    }

    pub(crate) fn extend_into(self, out: &mut Vec<GreenChild>) {
        match self {
            Self::None => {}
            Self::One(item) => out.push(item),
            Self::Many(items) => out.extend(items),
        }
    }

    pub(crate) fn for_each(self, mut visit: impl FnMut(GreenChild)) {
        match self {
            Self::None => {}
            Self::One(item) => visit(item),
            Self::Many(items) => {
                for item in items {
                    visit(item);
                }
            }
        }
    }
}
