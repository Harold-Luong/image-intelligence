use dinov2_engine::search_control::SearchCancellation;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

type ActiveSearch = Option<(String, SearchCancellation)>;
#[derive(Default)]
pub struct SearchState(Arc<Mutex<ActiveSearch>>);
pub struct SearchGuard {
    state: Arc<Mutex<ActiveSearch>>,
    id: String,
    pub token: SearchCancellation,
}
impl SearchState {
    pub fn begin(&self, id: String) -> Result<SearchGuard, String> {
        if id.is_empty() || id.len() > 128 {
            return Err("Mã tìm kiếm không hợp lệ".into());
        }
        let mut active = self.0.lock().map_err(|e| e.to_string())?;
        if active.is_some() {
            return Err("Một tìm kiếm khác đang chạy".into());
        }
        let token = SearchCancellation::default();
        *active = Some((id.clone(), token.clone()));
        Ok(SearchGuard {
            state: Arc::clone(&self.0),
            id,
            token,
        })
    }
    pub fn cancel(&self, id: &str) -> Result<bool, String> {
        let active = self.0.lock().map_err(|e| e.to_string())?;
        if let Some((_, token)) = active.as_ref().filter(|(active_id, _)| active_id == id) {
            token.cancel();
            return Ok(true);
        }
        Ok(false)
    }
}
impl Drop for SearchGuard {
    fn drop(&mut self) {
        if let Ok(mut active) = self.state.lock()
            && active.as_ref().is_some_and(|(id, _)| id == &self.id)
        {
            *active = None;
        }
    }
}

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

    #[test]
    fn cancellation_only_targets_active_request_and_releases_on_drop() {
        let state = SearchState::default();
        let first = state.begin("first".into()).unwrap();
        assert!(!state.cancel("old").unwrap());
        assert!(first.token.check().is_ok());
        assert!(state.cancel("first").unwrap());
        assert!(first.token.check().is_err());
        assert!(state.begin("second".into()).is_err());
        drop(first);
        let second = state.begin("second".into()).unwrap();
        assert!(!state.cancel("first").unwrap());
        assert!(second.token.check().is_ok());
    }
}
