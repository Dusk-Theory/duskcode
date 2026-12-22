//! A chat keeps its own mode independently of the default for new chats.

use anyhow::{Context, Result};

use super::State;

impl State {
    /// The mode the chat's turns take up; `None` for a legacy chat without a selection.
    pub async fn chat_mode(&self, thread_id: &str) -> Result<Option<String>> {
        let mode: Option<Option<String>> =
            sqlx::query_scalar("SELECT mode FROM threads WHERE id = ?")
                .bind(thread_id)
                .fetch_optional(&self.pool)
                .await
                .context("read the chat's mode")?;
        Ok(mode.flatten())
    }

    /// The user wrote to the chat in `mode`: its turns take that one up from now on.
    pub async fn set_chat_mode(&self, thread_id: &str, mode: &str) -> Result<()> {
        let result =
            sqlx::query("UPDATE threads SET mode = ? WHERE id = ? AND parent_thread_id IS NULL")
                .bind(mode)
                .bind(thread_id)
                .execute(&self.pool)
                .await
                .context("store the chat's mode")?;
        anyhow::ensure!(
            result.rows_affected() == 1,
            "thread {thread_id} is not a chat"
        );
        Ok(())
    }
}
