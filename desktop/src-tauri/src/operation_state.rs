use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub struct OperationState(Arc<AtomicBool>);

pub struct OperationGuard(Arc<AtomicBool>);

impl OperationState {
    pub fn begin(&self) -> Result<OperationGuard, String> {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "Một thao tác khác đang chạy. Vui lòng đợi hoàn tất.".to_string())?;
        Ok(OperationGuard(Arc::clone(&self.0)))
    }
}

impl Drop for OperationGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_file_operation_runs_at_a_time() {
        let state = OperationState::default();
        let guard = state.begin().unwrap();
        assert!(state.begin().is_err());
        drop(guard);
        assert!(state.begin().is_ok());
    }
}
