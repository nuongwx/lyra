mod demo;
#[cfg(windows)]
mod smtc;

use std::sync::Arc;

use lyra_core::PlaybackSource;

pub use demo::DemoSource;
#[cfg(windows)]
pub use smtc::SmtcSource;

pub fn default_sources() -> Vec<Arc<dyn PlaybackSource>> {
    vec![
        #[cfg(windows)]
        Arc::new(SmtcSource),
    ]
}
