mod engine;
mod error;
mod model;
pub mod normalize;
mod remote;
mod resolver;
mod select;
mod traits;

pub use engine::{Engine, EngineConfig, EngineOutput};
pub use error::{Error, Result};
pub use model::{
    Command, LyricLine, LyricWord, Lyrics, LyricsState, Playback, PlaybackStatus, Repeat, Track,
};
pub use remote::Remote;
pub use resolver::LyricsResolver;
pub use select::{select_player, PlayerPreference};
pub use traits::{LyricsCache, LyricsProvider, PlaybackSource};
