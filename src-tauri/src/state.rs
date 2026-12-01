use std::sync::atomic::{AtomicBool, AtomicU64};

#[derive(Default)]
pub struct AppState {
    pub expanded: AtomicBool,
    pub anim_epoch: AtomicU64,
}
