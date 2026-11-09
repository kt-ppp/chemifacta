//! Append-mostly sequence stored as shared chunks (copy-on-write, W4).
//!
//! Cloning copies only the chunk pointers, so the daily `World` transaction
//! and the full-archive copy of `Economy::commit` no longer grow with the
//! ledger or the replay log. A write copies at most the one chunk it touches
//! when that chunk is still shared with a clone. Equality, iteration and
//! serialization see only the elements: the chunk layout is never saved.
use std::{collections::VecDeque, fmt, sync::Arc};

/// Elements per chunk. Every chunk but the last holds exactly this many
/// (the first may have a consumed `head`), so indexing is arithmetic.
pub(crate) const CHUNK: usize = 256;

#[derive(Clone)]
pub(crate) struct Chunked<T> {
    chunks: VecDeque<Arc<Vec<T>>>,
    /// Elements already removed from the front of the first chunk.
    head: usize,
    len: usize,
}

impl<T> Default for Chunked<T> {
    fn default() -> Self {
        Self {
            chunks: VecDeque::new(),
            head: 0,
            len: 0,
        }
    }
}

impl<T: Clone> Chunked<T> {
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn position(&self, index: usize) -> (usize, usize) {
        let global = self.head + index;
        (global / CHUNK, global % CHUNK)
    }

    pub(crate) fn get(&self, index: usize) -> Option<&T> {
        if index >= self.len {
            return None;
        }
        let (chunk, offset) = self.position(index);
        Some(&self.chunks[chunk][offset])
    }

    /// Copies the chunk first if a clone still shares it.
    pub(crate) fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        if index >= self.len {
            return None;
        }
        let (chunk, offset) = self.position(index);
        Some(&mut Arc::make_mut(&mut self.chunks[chunk])[offset])
    }

    pub(crate) fn first(&self) -> Option<&T> {
        self.get(0)
    }

    #[cfg(test)]
    pub(crate) fn last(&self) -> Option<&T> {
        self.len.checked_sub(1).and_then(|i| self.get(i))
    }

    pub(crate) fn push(&mut self, value: T) {
        match self.chunks.back_mut() {
            Some(last) if last.len() < CHUNK => Arc::make_mut(last).push(value),
            _ => {
                let mut chunk = Vec::with_capacity(CHUNK);
                chunk.push(value);
                self.chunks.push_back(Arc::new(chunk));
            }
        }
        self.len += 1;
    }

    /// Removes the first element without touching shared chunks.
    pub(crate) fn pop_front(&mut self) -> Option<T> {
        let first = self.chunks.front()?;
        let value = first[self.head].clone();
        self.head += 1;
        self.len -= 1;
        if self.head == first.len() {
            self.chunks.pop_front();
            self.head = 0;
        }
        Some(value)
    }

    pub(crate) fn truncate(&mut self, len: usize) {
        if len >= self.len {
            return;
        }
        if len == 0 {
            self.clear();
            return;
        }
        let end = self.head + len;
        let keep = end.div_ceil(CHUNK);
        self.chunks.truncate(keep);
        let last_len = end - (keep - 1) * CHUNK;
        let last = self.chunks.back_mut().expect("kept chunk");
        if last.len() > last_len {
            Arc::make_mut(last).truncate(last_len);
        }
        self.len = len;
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = &T> + '_ {
        let head = self.head;
        self.chunks
            .iter()
            .enumerate()
            .flat_map(move |(i, chunk)| chunk[if i == 0 { head } else { 0 }..].iter())
    }
}

impl<T: Clone> FromIterator<T> for Chunked<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut result = Self::default();
        for value in iter {
            result.push(value);
        }
        result
    }
}

impl<T: Clone + PartialEq> PartialEq for Chunked<T> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.iter().eq(other.iter())
    }
}

impl<T: Clone + fmt::Debug> fmt::Debug for Chunked<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(c: &Chunked<u32>) -> Vec<u32> {
        c.iter().copied().collect()
    }

    #[test]
    fn push_pop_truncate_and_shared_clones_behave_like_a_deque() {
        let mut a: Chunked<u32> = (0..1000).collect();
        let snapshot = a.clone();
        let mut reference: VecDeque<u32> = (0..1000).collect();
        for step in 0..3000u32 {
            match step % 7 {
                0 | 1 | 2 => {
                    a.push(step);
                    reference.push_back(step);
                }
                3 => {
                    assert_eq!(a.pop_front(), reference.pop_front());
                }
                4 => {
                    let len = a.len().saturating_sub(3);
                    a.truncate(len);
                    reference.truncate(len);
                }
                5 => {
                    if let Some(i) = a.len().checked_sub(1).map(|n| n / 2) {
                        *a.get_mut(i).unwrap() += 1;
                        reference[i] += 1;
                    }
                }
                _ => {
                    let b = a.clone();
                    assert_eq!(b, a);
                }
            }
            assert_eq!(a.len(), reference.len());
            assert_eq!(a.first(), reference.front());
            assert_eq!(a.last(), reference.back());
        }
        assert_eq!(model(&a), reference.iter().copied().collect::<Vec<_>>());
        assert_eq!(
            a.iter().rev().copied().collect::<Vec<_>>(),
            reference.iter().rev().copied().collect::<Vec<_>>()
        );
        // The early clone never saw any later write.
        assert_eq!(model(&snapshot), (0..1000).collect::<Vec<_>>());
        while a.pop_front().is_some() {}
        assert!(a.is_empty() && a.first().is_none());
        a.push(7);
        assert_eq!(model(&a), vec![7]);
        a.truncate(0);
        assert!(a.is_empty());
    }
}
