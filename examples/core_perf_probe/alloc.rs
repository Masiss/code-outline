//! Process-local counting allocator used only by the measurement binary.
//! This keeps allocation accounting out of the library under test.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

pub struct CountingAlloc;

static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
static TOTAL_ALLOCATED: AtomicU64 = AtomicU64::new(0);
static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static REALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static FREE_CALLS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default)]
pub struct AllocSnapshot {
    pub live_bytes: u64,
    pub peak_bytes: u64,
    pub total_allocated_bytes: u64,
    pub alloc_calls: u64,
    pub realloc_calls: u64,
    pub free_calls: u64,
}

pub fn snapshot() -> AllocSnapshot {
    AllocSnapshot {
        live_bytes: LIVE.load(Ordering::Relaxed),
        peak_bytes: PEAK.load(Ordering::Relaxed),
        total_allocated_bytes: TOTAL_ALLOCATED.load(Ordering::Relaxed),
        alloc_calls: ALLOC_CALLS.load(Ordering::Relaxed),
        realloc_calls: REALLOC_CALLS.load(Ordering::Relaxed),
        free_calls: FREE_CALLS.load(Ordering::Relaxed),
    }
}

pub fn reset_peak() {
    PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
}

fn update_peak(candidate: u64) {
    let mut peak = PEAK.load(Ordering::Relaxed);
    while candidate > peak {
        match PEAK.compare_exchange_weak(peak, candidate, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(current) => peak = current,
        }
    }
}

fn add_live(bytes: u64) {
    let new = LIVE
        .fetch_add(bytes, Ordering::Relaxed)
        .saturating_add(bytes);
    update_peak(new);
}

fn sub_live(bytes: u64) {
    let _ = LIVE.fetch_sub(bytes, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarding the same layout to the system allocator.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let size = layout.size() as u64;
            add_live(size);
            TOTAL_ALLOCATED.fetch_add(size, Ordering::Relaxed);
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarding the same layout to the system allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            let size = layout.size() as u64;
            add_live(size);
            TOTAL_ALLOCATED.fetch_add(size, Ordering::Relaxed);
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: caller guarantees ptr/layout came from this allocator.
        unsafe { System.dealloc(ptr, layout) };
        if !ptr.is_null() {
            sub_live(layout.size() as u64);
            FREE_CALLS.fetch_add(1, Ordering::Relaxed);
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old_size = layout.size() as u64;
        // SAFETY: caller guarantees ptr/layout came from this allocator.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            let new_size = new_size as u64;
            if !ptr.is_null() {
                sub_live(old_size);
            }
            add_live(new_size);
            TOTAL_ALLOCATED.fetch_add(new_size, Ordering::Relaxed);
            REALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        } else if new_size == 0 && !ptr.is_null() {
            sub_live(old_size);
            FREE_CALLS.fetch_add(1, Ordering::Relaxed);
        }
        new_ptr
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;
