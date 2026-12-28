mod cache;
mod local;
pub mod lrc;
mod lrclib;
mod lyricsfile;

use std::{path::PathBuf, sync::Arc};

use lyra_core::{LyricsCache, LyricsProvider, LyricsResolver, Result};

pub use cache::FileCache;
pub use local::LocalFiles;
pub use lrclib::{LrclibClient, LrclibExact, LrclibSearch};

#[derive(Debug, Clone, Default)]
pub struct LyricsConfig {
    pub local_dir: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
}

pub fn build_resolver(config: LyricsConfig) -> Result<LyricsResolver> {
    let lrclib = Arc::new(LrclibClient::new(lrclib::BASE_URL)?);

    let mut providers: Vec<Arc<dyn LyricsProvider>> = Vec::new();
    if let Some(dir) = config.local_dir {
        providers.push(Arc::new(LocalFiles::new(dir)));
    }
    providers.push(Arc::new(LrclibExact::new(lrclib.clone())));
    providers.push(Arc::new(LrclibSearch::new(lrclib)));

    let cache = config.cache_dir.map(|dir| Arc::new(FileCache::new(dir)) as Arc<dyn LyricsCache>);
    Ok(LyricsResolver::new(providers, cache))
}
