use std::sync::Arc;

use lyra_core::{select_player, PlaybackSource, PlayerPreference};
use lyra_lyrics::{build_resolver, LyricsConfig};
use lyra_sources::{default_sources, DemoSource};

#[tokio::main]
async fn main() -> lyra_core::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let sources: Vec<Arc<dyn PlaybackSource>> = if std::env::args().any(|arg| arg == "--demo") {
        vec![Arc::new(DemoSource::default())]
    } else {
        default_sources()
    };

    let mut players = Vec::new();
    for source in &sources {
        for player in source.players().await? {
            println!(
                "[{}] {}: {:?} \"{}\" by \"{}\" at {}s of {}s",
                source.id(),
                player.player_name,
                player.status,
                player.track.title,
                player.track.artist,
                player.position_ms / 1_000,
                player.track.duration_ms.unwrap_or(0) / 1_000,
            );
            match source.cover(&player.player_id).await {
                Ok(Some(cover)) => println!("  Cover: {} bytes", cover.len()),
                Ok(None) => println!("  No cover"),
                Err(error) => println!("  Can't read the cover: {error}"),
            }
            players.push(player);
        }
    }

    let Some(picked) = select_player(players, &PlayerPreference::default(), None) else {
        println!("\nNothing to follow. Is Spotify open with a song loaded?");
        return Ok(());
    };
    println!("\nFollowing {}: {}", picked.player_name, picked.track.title);

    match build_resolver(LyricsConfig::default())?.resolve(&picked.track).await? {
        None => println!("No lyrics found."),
        Some(lyrics) => println!(
            "Lyrics from {}: synced={} instrumental={} lines={} with word timing={}",
            lyrics.provider,
            lyrics.synced,
            lyrics.instrumental,
            lyrics.lines.len(),
            lyrics.lines.iter().filter(|line| !line.words.is_empty()).count(),
        ),
    }
    Ok(())
}
