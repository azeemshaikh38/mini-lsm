// Copyright (c) 2022-2025 Alex Chi Z
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

#![allow(unused_variables)] // TODO(you): remove this lint after implementing this mod
#![allow(dead_code)] // TODO(you): remove this lint after implementing this mod

use std::cmp::{self};
use std::collections::BinaryHeap;

use anyhow::Result;

use crate::key::KeySlice;

use super::StorageIterator;

struct HeapWrapper<I: StorageIterator>(pub usize, pub Box<I>);

impl<I: StorageIterator> PartialEq for HeapWrapper<I> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == cmp::Ordering::Equal
    }
}

impl<I: StorageIterator> Eq for HeapWrapper<I> {}

impl<I: StorageIterator> PartialOrd for HeapWrapper<I> {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<I: StorageIterator> Ord for HeapWrapper<I> {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.1
            .key()
            .cmp(&other.1.key())
            .then(self.0.cmp(&other.0))
            .reverse()
    }
}

/// Merge multiple iterators of the same type. If the same key occurs multiple times in some
/// iterators, prefer the one with smaller index.
pub struct MergeIterator<I: StorageIterator> {
    iters: BinaryHeap<HeapWrapper<I>>,
    current: Option<HeapWrapper<I>>,
}

impl<I: StorageIterator> MergeIterator<I> {
    pub fn create(iters: Vec<Box<I>>) -> Self {
        if iters.is_empty() {
            return Self {
                iters: BinaryHeap::new(),
                current: None,
            };
        }

        let mut heap = BinaryHeap::new();
        for (idx, iter) in iters.into_iter().enumerate() {
            if iter.is_valid() {
                heap.push(HeapWrapper(idx, iter));
            }
        }

        let current = heap.pop();
        Self {
            iters: heap,
            current,
        }
    }
}

impl<I: 'static + for<'a> StorageIterator<KeyType<'a> = KeySlice<'a>>> StorageIterator
    for MergeIterator<I>
{
    type KeyType<'a> = KeySlice<'a>;

    fn key(&self) -> KeySlice<'_> {
        self.current.as_ref().unwrap().1.key()
    }

    fn value(&self) -> &[u8] {
        self.current.as_ref().unwrap().1.value()
    }

    fn is_valid(&self) -> bool {
        self.current
            .as_ref()
            .map(|x| x.1.is_valid())
            .unwrap_or(false)
    }

    fn next(&mut self) -> Result<()> {
        // Pop and advance any duplicate keys from other iterators matching current's key.
        // This will run k*O(logN) operations.
        // where, k is the number of iterators containing the duplicate key
        //        N is the number of total iterators in the min-heap.
        while let Some(mut inner_iter) = self.iters.peek_mut() {
            if inner_iter.1.key() == self.current.as_ref().unwrap().1.key() {
                // Advance to next and remove from min-heap if invalid.
                if let Err(e) = inner_iter.1.next() {
                    std::collections::binary_heap::PeekMut::pop(inner_iter);
                    return Err(e);
                }
                if !inner_iter.1.is_valid() {
                    std::collections::binary_heap::PeekMut::pop(inner_iter);
                }
            } else {
                break;
            }
        }

        self.current.as_mut().unwrap().1.next()?;
        if !self.current.as_ref().unwrap().1.is_valid() {
            self.current = self.iters.pop();
        } else if let Some(mut top) = self.iters.peek_mut() {
            // Rust's BinaryHeap is a max-heap. So if `self.current` > top, then there is no reason
            // to modify `self.current`. If not, we do a memory swap and PeekMut::Drop will reorder
            // the heap.
            if *self.current.as_ref().unwrap() < *top {
                std::mem::swap(self.current.as_mut().unwrap(), &mut *top);
            }
        }

        Ok(())
    }

    fn num_active_iterators(&self) -> usize {
        self.current
            .as_ref()
            .map(|x| x.1.num_active_iterators())
            .unwrap_or(0)
            + self
                .iters
                .iter()
                .map(|x| x.1.num_active_iterators())
                .sum::<usize>()
    }
}
