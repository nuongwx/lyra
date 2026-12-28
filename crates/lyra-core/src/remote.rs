use std::{sync::Arc, time::Duration};

use tokio::sync::{watch, Notify};

use crate::{Command, Error, Playback, PlaybackSource, Result};

const PLAYER_REPORTS_BACK_WITHIN: Duration = Duration::from_millis(120);

#[derive(Clone)]
pub struct Remote {
    pub(crate) sources: Vec<Arc<dyn PlaybackSource>>,
    pub(crate) playback: watch::Receiver<Option<Playback>>,
    pub(crate) nudge: Arc<Notify>,
}

impl Remote {
    pub async fn send(&self, command: Command) -> Result<()> {
        let player = self.playback.borrow().clone();
        let Some(player) = player else {
            return Err(Error::Command("nothing is playing".into()));
        };
        for source in &self.sources {
            if source.control(&player.player_id, command).await? {
                tokio::time::sleep(PLAYER_REPORTS_BACK_WITHIN).await;
                self.nudge.notify_one();
                return Ok(());
            }
        }
        Err(Error::Command(format!("{} can’t be controlled", player.player_name)))
    }
}
