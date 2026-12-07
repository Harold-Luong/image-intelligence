//! Cooperative cancellation: cache entries completed before cancellation remain reusable.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default)]
pub struct SearchCancellation(Arc<AtomicBool>);

#[derive(Debug)]
pub struct SearchCancelled;
impl std::fmt::Display for SearchCancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Đã hủy tìm kiếm")
    }
}
impl std::error::Error for SearchCancelled {}
impl SearchCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn check(&self) -> anyhow::Result<()> {
        if self.0.load(Ordering::Acquire) {
            Err(SearchCancelled.into())
        } else {
            Ok(())
        }
    }
}
