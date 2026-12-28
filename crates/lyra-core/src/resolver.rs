use std::{sync::Arc, time::Duration};

use crate::{Error, Lyrics, LyricsCache, LyricsProvider, Result, Track};

const LOOK_FOR_WORD_TIMING_FOR: Duration = Duration::from_secs(2);

pub struct LyricsResolver {
    providers: Vec<Arc<dyn LyricsProvider>>,
    cache: Option<Arc<dyn LyricsCache>>,
}

impl LyricsResolver {
    pub fn new(
        providers: Vec<Arc<dyn LyricsProvider>>,
        cache: Option<Arc<dyn LyricsCache>>,
    ) -> Self {
        Self { providers, cache }
    }

    pub async fn resolve(&self, track: &Track) -> Result<Option<Lyrics>> {
        let (local, local_error) = self.ask(track, true).await;
        if local.as_ref().is_some_and(|lyrics| lyrics.quality() > 0) {
            return Ok(local);
        }

        if let Some(cache) = &self.cache {
            if let Some(cached) = cache.get(track).await {
                return Ok(prefer(local, cached));
            }
        }

        let (remote, remote_error) = self.ask(track, false).await;
        if let Some(cache) = &self.cache {
            if remote_error.is_none() || remote.as_ref().is_some_and(|l| l.quality() > 0) {
                cache.put(track, remote.as_ref()).await;
            }
        }

        match (prefer(local, remote), remote_error.or(local_error)) {
            (None, Some(error)) => Err(error),
            (found, _) => Ok(found),
        }
    }

    async fn ask(&self, track: &Track, local: bool) -> (Option<Lyrics>, Option<Error>) {
        let mut best: Option<Lyrics> = None;
        let mut first_error = None;
        for provider in self.providers.iter().filter(|p| p.is_local() == local) {
            let answer = if best.as_ref().is_some_and(|lyrics| lyrics.synced) {
                match tokio::time::timeout(LOOK_FOR_WORD_TIMING_FOR, provider.fetch(track)).await {
                    Ok(answer) => answer,
                    Err(_) => break,
                }
            } else {
                provider.fetch(track).await
            };
            match answer {
                Ok(Some(lyrics)) if lyrics.is_best_possible() => {
                    return (Some(lyrics), first_error)
                }
                Ok(Some(lyrics)) => best = Lyrics::better(best, Some(lyrics)),
                Ok(None) => tracing::debug!(provider = provider.id(), "no lyrics"),
                Err(error) => {
                    tracing::warn!(provider = provider.id(), %error, "lyrics lookup failed");
                    first_error = first_error.or(Some(error));
                }
            }
        }
        (best, first_error)
    }
}

fn prefer(local: Option<Lyrics>, other: Option<Lyrics>) -> Option<Lyrics> {
    match (local, other) {
        (Some(_), Some(other)) if other.synced => Some(other),
        (Some(local), _) => Some(local),
        (None, other) => other,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    };

    use async_trait::async_trait;

    use super::*;
    use crate::{LyricLine, LyricWord};

    struct Fake {
        id: &'static str,
        local: bool,
        answer: Result<Option<Lyrics>>,
        delay: Duration,
        calls: AtomicUsize,
    }

    impl Fake {
        fn new(id: &'static str, answer: Result<Option<Lyrics>>) -> Arc<Self> {
            Self::slow(id, answer, Duration::ZERO)
        }

        fn slow(id: &'static str, answer: Result<Option<Lyrics>>, delay: Duration) -> Arc<Self> {
            Arc::new(Self { id, local: false, answer, delay, calls: AtomicUsize::new(0) })
        }

        fn local(id: &'static str, answer: Result<Option<Lyrics>>) -> Arc<Self> {
            let (delay, calls) = (Duration::ZERO, AtomicUsize::new(0));
            Arc::new(Self { id, local: true, answer, delay, calls })
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    #[async_trait]
    impl LyricsProvider for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn is_local(&self) -> bool {
            self.local
        }
        async fn fetch(&self, _: &Track) -> Result<Option<Lyrics>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(self.delay).await;
            self.answer.clone()
        }
    }

    #[derive(Default)]
    struct MemoryCache(Mutex<Option<Option<Lyrics>>>);

    #[async_trait]
    impl LyricsCache for MemoryCache {
        async fn get(&self, _: &Track) -> Option<Option<Lyrics>> {
            self.0.lock().expect("lock").clone()
        }
        async fn put(&self, _: &Track, lyrics: Option<&Lyrics>) {
            *self.0.lock().expect("lock") = Some(lyrics.cloned());
        }
    }

    fn track() -> Track {
        Track { title: "T".into(), artist: "A".into(), album: "B".into(), duration_ms: None }
    }

    fn synced(id: &str) -> Lyrics {
        Lyrics::synced(id, vec![LyricLine::new(Some(0), "la")])
    }

    fn with_words(id: &str) -> Lyrics {
        let word = LyricWord { time_ms: 0, end_ms: None, text: "la".into() };
        Lyrics::synced(id, vec![LyricLine { words: vec![word], ..LyricLine::new(Some(0), "la") }])
    }

    fn failure() -> Result<Option<Lyrics>> {
        Err(Error::Provider("offline".into()))
    }

    #[tokio::test]
    async fn synced_beats_an_earlier_plain_answer() {
        let plain = Fake::new("plain", Ok(Some(Lyrics::plain("plain", "la"))));
        let resolver =
            LyricsResolver::new(vec![plain, Fake::new("sync", Ok(Some(synced("sync"))))], None);
        let found = resolver.resolve(&track()).await.expect("ok").expect("found");
        assert_eq!(found.provider, "sync");
    }

    #[tokio::test(start_paused = true)]
    async fn word_timing_is_worth_a_short_wait() {
        for (seconds, expected) in [(1, "words"), (10, "sync")] {
            let delay = Duration::from_secs(seconds);
            let words = Fake::slow("words", Ok(Some(with_words("words"))), delay);
            let sync = Fake::new("sync", Ok(Some(synced("sync"))));
            let found = LyricsResolver::new(vec![sync, words], None).resolve(&track()).await;
            assert_eq!(found.expect("ok").expect("found").provider, expected);
        }
    }

    #[tokio::test]
    async fn a_failed_improvement_does_not_matter() {
        let cache = Arc::new(MemoryCache::default());
        let sync = Fake::new("sync", Ok(Some(synced("sync"))));
        let providers: Vec<Arc<dyn LyricsProvider>> = vec![sync, Fake::new("down", failure())];
        let resolver = LyricsResolver::new(providers, Some(cache.clone()));
        assert!(resolver.resolve(&track()).await.expect("ok").is_some());
        assert!(cache.get(&track()).await.is_some());
    }

    #[tokio::test]
    async fn falls_back_to_plain_even_if_a_later_provider_fails() {
        let plain = Fake::new("plain", Ok(Some(Lyrics::plain("plain", "la"))));
        let cache = Arc::new(MemoryCache::default());
        let resolver =
            LyricsResolver::new(vec![plain, Fake::new("down", failure())], Some(cache.clone()));
        let found = resolver.resolve(&track()).await.expect("ok").expect("found");
        assert_eq!(found.provider, "plain");
        assert_eq!(cache.get(&track()).await, None, "an improvable result must not be cached");
    }

    #[tokio::test]
    async fn an_error_is_reported_only_when_nothing_was_found() {
        let resolver = LyricsResolver::new(
            vec![Fake::new("down", failure()), Fake::new("none", Ok(None))],
            None,
        );
        assert!(resolver.resolve(&track()).await.is_err());
    }

    #[tokio::test]
    async fn remembers_answers_including_misses() {
        let remote = Fake::new("none", Ok(None));
        let resolver =
            LyricsResolver::new(vec![remote.clone()], Some(Arc::new(MemoryCache::default())));
        assert_eq!(resolver.resolve(&track()).await.expect("ok"), None);
        assert_eq!(resolver.resolve(&track()).await.expect("ok"), None);
        assert_eq!(remote.calls(), 1);
    }

    #[tokio::test]
    async fn local_files_win_over_the_cache() {
        let cache = Arc::new(MemoryCache::default());
        cache.put(&track(), Some(&synced("cached"))).await;
        let remote = Fake::new("remote", Ok(Some(synced("remote"))));
        let local = Fake::local("local", Ok(Some(synced("local"))));
        let resolver = LyricsResolver::new(vec![remote.clone(), local], Some(cache));
        let found = resolver.resolve(&track()).await.expect("ok").expect("found");
        assert_eq!(found.provider, "local");
        assert_eq!(remote.calls(), 0);
    }
}
