//! Each chat keeps its selected mode across turns and restarts.

use std::sync::Arc;

use tracing::warn;

use super::Agent;
use anyhow::Result;

use crate::{catalog::modes::Modes, config::Config, runtime::thread::start::NO_PROMPT};

impl Agent {
    /// The settings for this thread's next step, with the chat's own mode laid over the
    /// setting's. A mode whose prompt is gone falls back to the setting's.
    pub(crate) async fn config_now(&self) -> Arc<Config> {
        let config = self.config.current();
        if self.depth != 0 {
            return config;
        }
        let stored = match self.state.chat_mode(&self.thread_id).await {
            Ok(stored) => stored,
            Err(error) => {
                warn!("thread {}: {error:#}", self.thread_id);
                return config;
            }
        };
        let mode = Modes::new(&self.modes_dir).effective(stored, config.mode());
        if mode == config.mode() {
            return config;
        }
        let mut own = (*config).clone();
        own.set_mode(mode);
        Arc::new(own)
    }

    /// The prompt of the mode this thread's next step runs in, as its system message.
    pub(crate) async fn mode_prompt(&self) -> Result<(String, String)> {
        let mode = self.config_now().await.mode().to_owned();
        let prompt = Modes::new(&self.modes_dir).prompt(&mode)?;
        let prompt = prompt.unwrap_or_else(|| NO_PROMPT.to_owned());
        Ok((mode, prompt))
    }
}
