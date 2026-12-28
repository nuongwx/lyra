use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use lyra_core::{
    normalize::{clean_title, fold, primary_artist},
    Error, Lyrics, LyricsProvider, Result, Track,
};
use reqwest::StatusCode;
use serde::Deserialize;

use crate::{lrc, lyricsfile};

pub(crate) const BASE_URL: &str = "https://lrclib.net";
const USER_AGENT: &str =
    concat!("lyra/", env!("CARGO_PKG_VERSION"), " (", env!("CARGO_PKG_REPOSITORY"), ")");

const LINE_TIMING_TOLERANCE_MS: u64 = 3_000;
const WORD_TIMING_TOLERANCE_MS: u64 = 1_000;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    track_name: Option<String>,
    artist_name: Option<String>,
    #[serde(rename = "duration")]
    duration_seconds: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
    lyricsfile: Option<String>,
}

impl Record {
    fn off_by_ms(&self, track: &Track) -> Option<u64> {
        let ours = track.duration_ms?;
        let theirs = Duration::try_from_secs_f64(self.duration_seconds?).ok()?.as_millis();
        Some(ours.abs_diff(u64::try_from(theirs).ok()?))
    }

    fn fits(&self, track: &Track) -> bool {
        self.off_by_ms(track).is_none_or(|off| off <= LINE_TIMING_TOLERANCE_MS)
    }

    fn is_same_song(&self, track: &Track) -> bool {
        let (Some(title), Some(artist)) = (&self.track_name, &self.artist_name) else {
            return false;
        };
        let theirs = fold(artist);
        let same_artist = [track.artist.as_str(), primary_artist(&track.artist)]
            .into_iter()
            .map(fold)
            .any(|ours| !ours.is_empty() && format!(" {theirs} ").contains(&format!(" {ours} ")));
        same_artist && fold(&clean_title(title)) == fold(&clean_title(&track.title))
    }

    fn into_lyrics(self, provider: &str, track: &Track) -> Option<Lyrics> {
        let fits = self.fits(track);
        if self.instrumental {
            return fits.then(|| Lyrics::instrumental(provider));
        }
        if self.off_by_ms(track).is_some_and(|off| off <= WORD_TIMING_TOLERANCE_MS) {
            if let Some(lines) = self.lyricsfile.as_deref().and_then(lyricsfile::parse) {
                return Some(Lyrics::synced(provider, lines));
            }
        }
        let timed = self.synced_lyrics.as_deref().and_then(lrc::parse);
        if let Some(lines) = timed.clone().filter(|_| fits) {
            return Some(Lyrics::synced(provider, lines));
        }
        let plain = self.plain_lyrics.filter(|text| !text.trim().is_empty()).or_else(|| {
            timed.map(|lines| lines.into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n"))
        })?;
        Some(Lyrics::plain(provider, &plain))
    }
}

#[derive(Debug)]
pub struct LrclibClient {
    http: reqwest::Client,
    base_url: String,
}

impl LrclibClient {
    pub fn new(base_url: &str) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(provider_error)?;
        Ok(Self { http, base_url: base_url.trim_end_matches('/').to_owned() })
    }

    async fn get(&self, track: &Track, duration_ms: u64) -> Result<Option<Record>> {
        let seconds = ((duration_ms + 500) / 1_000).to_string();
        let query = [
            ("track_name", track.title.as_str()),
            ("artist_name", track.artist.as_str()),
            ("album_name", track.album.as_str()),
            ("duration", seconds.as_str()),
        ];
        let url = format!("{}/api/get", self.base_url);
        let response = self.http.get(url).query(&query).send().await.map_err(provider_error)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let response = response.error_for_status().map_err(provider_error)?;
        response.json().await.map(Some).map_err(provider_error)
    }

    async fn search(&self, title: &str, artist: &str) -> Result<Vec<Record>> {
        let url = format!("{}/api/search", self.base_url);
        let query = [("track_name", title), ("artist_name", artist)];
        let response = self.http.get(url).query(&query).send().await.map_err(provider_error)?;
        response.error_for_status().map_err(provider_error)?.json().await.map_err(provider_error)
    }
}

fn provider_error(error: reqwest::Error) -> Error {
    Error::Provider(format!("LRCLIB: {}", error.without_url()))
}

pub struct LrclibExact(Arc<LrclibClient>);

impl LrclibExact {
    pub fn new(client: Arc<LrclibClient>) -> Self {
        Self(client)
    }
}

#[async_trait]
impl LyricsProvider for LrclibExact {
    fn id(&self) -> &'static str {
        "lrclib"
    }

    async fn fetch(&self, track: &Track) -> Result<Option<Lyrics>> {
        let Some(duration_ms) = track.duration_ms.filter(|_| !track.album.is_empty()) else {
            return Ok(None);
        };
        let record = self.0.get(track, duration_ms).await?;
        Ok(record.and_then(|record| record.into_lyrics(self.id(), track)))
    }
}

pub struct LrclibSearch(Arc<LrclibClient>);

impl LrclibSearch {
    pub fn new(client: Arc<LrclibClient>) -> Self {
        Self(client)
    }
}

#[async_trait]
impl LyricsProvider for LrclibSearch {
    fn id(&self) -> &'static str {
        "lrclib-search"
    }

    async fn fetch(&self, track: &Track) -> Result<Option<Lyrics>> {
        let title = clean_title(&track.title);
        let mut artists = vec![track.artist.trim(), primary_artist(&track.artist)];
        artists.dedup();

        let mut best: Option<Lyrics> = None;
        for artist in artists {
            let mut records = self.0.search(&title, artist).await?;
            records.retain(|record| record.is_same_song(track));
            records.sort_by_key(|record| record.off_by_ms(track).unwrap_or(u64::MAX));
            for lyrics in records.into_iter().filter_map(|r| r.into_lyrics(self.id(), track)) {
                if lyrics.is_best_possible() {
                    return Ok(Some(lyrics));
                }
                best = Lyrics::better(best, Some(lyrics));
            }
            if best.as_ref().is_some_and(|lyrics| lyrics.synced) {
                break;
            }
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};
    use wiremock::{
        matchers::{method, path, query_param},
        Mock, MockServer, ResponseTemplate,
    };

    use super::*;

    fn track() -> Track {
        Track {
            title: "Song - 2011 Remaster".into(),
            artist: "Band, Guest".into(),
            album: "Album".into(),
            duration_ms: Some(200_400),
        }
    }

    fn record(artist: &str, duration: f64, synced: Option<&str>) -> Value {
        json!({
            "trackName": "Song", "artistName": artist, "duration": duration,
            "instrumental": false, "plainLyrics": "plain words", "syncedLyrics": synced,
        })
    }

    async fn client(server: &MockServer) -> Arc<LrclibClient> {
        Arc::new(LrclibClient::new(&server.uri()).expect("client"))
    }

    async fn search_answers(server: &MockServer, artist: &str, body: Value) {
        Mock::given(method("GET"))
            .and(path("/api/search"))
            .and(query_param("track_name", "Song"))
            .and(query_param("artist_name", artist))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn exact_sends_everything_and_reads_synced_lyrics() {
        let server = MockServer::start().await;
        Mock::given(path("/api/get"))
            .and(query_param("track_name", "Song - 2011 Remaster"))
            .and(query_param("artist_name", "Band, Guest"))
            .and(query_param("album_name", "Album"))
            .and(query_param("duration", "200"))
            .respond_with(ResponseTemplate::new(200).set_body_json(record(
                "Band",
                200.0,
                Some("[00:01.00]hi"),
            )))
            .expect(1)
            .mount(&server)
            .await;
        let found = LrclibExact::new(client(&server).await).fetch(&track()).await.expect("ok");
        let found = found.expect("found");
        assert!(found.synced);
        assert_eq!(found.lines[0].text, "hi");
    }

    #[tokio::test]
    async fn exact_tells_missing_from_broken() {
        let server = MockServer::start().await;
        let exact = LrclibExact::new(client(&server).await);
        assert_eq!(exact.fetch(&track()).await.expect("404 is a miss"), None);
        Mock::given(path("/api/get")).respond_with(ResponseTemplate::new(503)).mount(&server).await;
        assert!(exact.fetch(&track()).await.is_err());
    }

    #[tokio::test]
    async fn search_picks_the_closest_synced_recording() {
        let server = MockServer::start().await;
        let body = json!([
            record("Band", 260.0, Some("[00:01.00]live cut")),
            record("Other", 200.0, Some("[00:01.00]cover")),
            record("Band", 202.0, Some("[00:01.00]right one")),
            record("Band", 200.0, None),
        ]);
        search_answers(&server, "Band, Guest", body).await;
        let found = LrclibSearch::new(client(&server).await).fetch(&track()).await.expect("ok");
        assert_eq!(found.expect("found").lines[0].text, "right one");
    }

    #[tokio::test]
    async fn search_prefers_word_timing_from_the_same_recording() {
        let words = |duration: f64, text: &str| {
            let mut record = record("Band", duration, Some("[00:01.00]line"));
            record["lyricsfile"] = json!(format!(
                "lines:\n- text: {text}\n  start_ms: 1000\n  words:\n  - text: {text}\n    start_ms: 1000"
            ));
            record
        };
        let server = MockServer::start().await;
        let body = json!([
            record("Band", 200.0, Some("[00:01.00]line")),
            words(202.5, "drifts"),
            words(201.0, "fits"),
        ]);
        search_answers(&server, "Band, Guest", body).await;
        let found = LrclibSearch::new(client(&server).await).fetch(&track()).await.expect("ok");
        assert_eq!(found.expect("found").lines[0].words[0].text, "fits");
    }

    #[tokio::test]
    async fn search_retries_with_the_first_artist_and_drops_bad_timing() {
        let server = MockServer::start().await;
        search_answers(&server, "Band, Guest", json!([])).await;
        search_answers(&server, "Band", json!([record("Band", 260.0, Some("[00:01.00]x"))])).await;
        let found = LrclibSearch::new(client(&server).await).fetch(&track()).await.expect("ok");
        let found = found.expect("found");
        assert!(!found.synced, "a recording a minute longer must not be used as synced");
        assert_eq!(found.lines[0].text, "plain words");
    }
}
