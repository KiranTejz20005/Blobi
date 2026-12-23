//! The one tokio runtime the services in this crate run on.
//!
//! The shell should call [`set_runtime`] with its own before [`crate::register`] (or call
//! `register` inside it). Without either, a small one is started the first time it is needed.
use std::sync::OnceLock;
use tokio::runtime::{Builder, Handle, Runtime};

static GIVEN: OnceLock<Handle> = OnceLock::new();
static OWN: OnceLock<Runtime> = OnceLock::new();

/// Makes the services run on the shell's runtime. The first call counts.
pub fn set_runtime(handle: Handle) {
    let _ = GIVEN.set(handle);
}

pub(crate) fn handle() -> Handle {
    if let Ok(h) = Handle::try_current() {
        return h;
    }
    if let Some(h) = GIVEN.get() {
        return h.clone();
    }
    OWN.get_or_init(|| {
        Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(8)
            .enable_all()
            .thread_name("blobi-services")
            .build()
            .expect("tokio runtime")
    })
    .handle()
    .clone()
}

#[cfg(test)]
mod tests {
    #[test]
    fn work_started_outside_a_runtime_shares_one() {
        let (a, b) = (super::handle(), super::handle());
        assert_eq!(a.id(), b.id());
        assert_eq!(a.block_on(async { super::handle().id() }), a.id());
    }
}
