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

use std::ops::Bound;
use std::sync::Arc;

use bytes::Bytes;
use crossbeam_skiplist::SkipMap;
use ouroboros::self_referencing;

pub type MemTableData = SkipMap<Bytes, Bytes>;

/// An independently owned range iterator over `MemTableData`.
///
/// # Why a self-referential (`ouroboros`) struct is needed:
/// `SkipMap::range` returns `Range<'a, ...>`, which borrows from `&'a SkipMap`.
/// Because Rust collection iterators borrow by reference (`&'a self`) rather than taking
/// shared ownership (`Arc<SkipMap>`), returning `Range<'a>` alone would tie the iterator's
/// lifetime `'a` to an external reference, preventing it from outliving stack frames or being
/// stored in composed structures (like `MergeIterator`).
///
/// By using `#[self_referencing]`, this struct:
/// 1. Owns `map: Arc<MemTableData>`, keeping the underlying heap memory alive (`Arc`).
/// 2. Borrows (`&'this SkipMap`) internally for `iter: Range<'this, ...>`.
///
/// This encapsulates the lifetime and borrowing mechanics inside `mem_table_data.rs`
/// so that consumers (`MemTableIterator`) remain simple, non-self-referencing wrappers.
#[self_referencing]
pub struct MemTableDataRangeIter {
    map: Arc<MemTableData>,
    #[borrows(map)]
    #[not_covariant]
    iter: crossbeam_skiplist::map::Range<'this, Bytes, (Bound<Bytes>, Bound<Bytes>), Bytes, Bytes>,
}

impl MemTableDataRangeIter {
    pub fn create(map: Arc<MemTableData>, lower: Bound<Bytes>, upper: Bound<Bytes>) -> Self {
        MemTableDataRangeIterBuilder {
            map,
            iter_builder: |map| map.range((lower, upper)),
        }
        .build()
    }

    pub fn next_entry(&mut self) -> Option<(Bytes, Bytes)> {
        self.with_iter_mut(|iter| {
            iter.next()
                .map(|entry| (entry.key().clone(), entry.value().clone()))
        })
    }
}
