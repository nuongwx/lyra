pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("playback source failed: {0}")]
    Source(String),
    #[error("lyrics provider failed: {0}")]
    Provider(String),
    #[error("{0}")]
    Command(String),
}
