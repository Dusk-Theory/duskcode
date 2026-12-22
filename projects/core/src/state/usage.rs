//! Durable counts of what the model uses from the context: skills loaded and MCP tools
//! called. One row per item gives the total across every thread; the per-thread rows give
//! one thread's counts. Counts are written when the use happens and never reset.

use anyhow::{Context, Result, ensure};
use dusk_protocol::system::UsageBucket;
use sqlx::Row;

use super::State;

/// What one item has been used for, across all threads and in one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemUsage {
    pub kind: String,
    /// The name the model calls it by: the skill name, or `server__tool`.
    pub name: String,
    pub uses_total: u64,
    /// Uses in `thread_id`, when the read was for one; zero otherwise.
    pub uses_in_chat: u64,
}

/// Kinds the counters keep, matching the CHECK in the migration.
pub const KIND_SKILL: &str = "skill";
pub const KIND_MCP_TOOL: &str = "mcp tool";

const KINDS: [&str; 2] = [KIND_SKILL, KIND_MCP_TOOL];

impl State {
    pub(crate) async fn model_usage(
        &self,
        since_ms: i64,
    ) -> Result<dusk_protocol::system::UsageTable> {
        use dusk_protocol::system::{ModelUsage, UsageTable};
        // Count each root chat once per provider/model and once across all models.
        let rows = sqlx::query(
            "WITH RECURSIVE tree(id,chat) AS (
          SELECT id,id FROM threads WHERE parent_thread_id IS NULL UNION ALL
          SELECT t.id,tree.chat FROM threads t JOIN tree ON t.parent_thread_id=tree.id
        ), calls AS (
          SELECT provider,model,chat,prompt_tokens,completion_tokens
          FROM model_usage u JOIN tree ON tree.id=u.thread_id WHERE u.created_at>=?
        )
        SELECT provider,model,COUNT(DISTINCT chat) chats,COUNT(*) n,
            SUM(prompt_tokens) input,SUM(completion_tokens) output
            FROM calls GROUP BY provider,model
        UNION ALL SELECT NULL,NULL,COUNT(DISTINCT chat),0,0,0 FROM calls",
        )
        .bind(since_ms)
        .fetch_all(&self.pool)
        .await
        .context("read model totals")?;
        let mut table = UsageTable::default();
        for row in rows {
            let chats = u64::try_from(row.try_get::<i64, _>("chats")?)?;
            let Some(model) = row.try_get::<Option<String>, _>("model")? else {
                table.chats = chats;
                continue;
            };
            table.models.push(ModelUsage {
                model,
                provider: row.try_get("provider")?,
                chats,
                calls: u64::try_from(row.try_get::<i64, _>("n")?)?,
                input: u64::try_from(row.try_get::<i64, _>("input")?)?,
                output: u64::try_from(row.try_get::<i64, _>("output")?)?,
            });
        }
        table.skills = self.skill_usage(since_ms).await?;
        Ok(table)
    }

    /// Model and cost as recorded when each call ran, including title and
    /// compaction calls. An archived chat's usage still counts.
    pub async fn usage_buckets(&self, since_ms: i64) -> Result<Vec<UsageBucket>> {
        let rows = sqlx::query(
            "SELECT (created_at / 86400000) * 86400000 AS day_ms, provider, model,
                    COUNT(*) AS calls, SUM(prompt_tokens) AS prompt_tokens,
                    SUM(completion_tokens) AS completion_tokens,
                    COALESCE(SUM(cost_micro_usd), 0) AS cost_micro_usd,
                    COUNT(*) - COUNT(cost_micro_usd) AS unpriced_calls
             FROM model_usage WHERE created_at >= ?
             GROUP BY day_ms, provider, model ORDER BY day_ms, provider, model",
        )
        .bind(since_ms)
        .fetch_all(&self.pool)
        .await
        .context("read model usage report")?;
        rows.into_iter()
            .map(|row| {
                Ok(UsageBucket {
                    day_ms: row.try_get("day_ms")?,
                    provider: row.try_get("provider")?,
                    model: row.try_get("model")?,
                    calls: u64::try_from(row.try_get::<i64, _>("calls")?)?,
                    prompt_tokens: u64::try_from(row.try_get::<i64, _>("prompt_tokens")?)?,
                    completion_tokens: u64::try_from(row.try_get::<i64, _>("completion_tokens")?)?,
                    cost_micro_usd: u64::try_from(row.try_get::<i64, _>("cost_micro_usd")?)?,
                    unpriced_calls: u64::try_from(row.try_get::<i64, _>("unpriced_calls")?)?,
                })
            })
            .collect()
    }

    /// Notes one use of `kind` named `name`, in `thread_id` when there is one.
    pub async fn record_item_use(
        &self,
        thread_id: Option<&str>,
        kind: &str,
        name: &str,
    ) -> Result<()> {
        ensure!(KINDS.contains(&kind), "unknown usage kind {kind:?}");
        ensure!(!name.trim().is_empty(), "usage needs a name");
        let mut transaction = self.begin().await.context("begin item use")?;
        // The insert stands on its own; only the count updates ride in the transaction.
        sqlx::query(
            "INSERT INTO item_usage (kind, name, uses_total) VALUES (?, ?, 0)
             ON CONFLICT (kind, name) DO NOTHING",
        )
        .bind(kind)
        .bind(name)
        .execute(&mut *transaction)
        .await
        .context("add the item usage row")?;
        sqlx::query(
            "UPDATE item_usage SET uses_total = uses_total + 1 WHERE kind = ? AND name = ?",
        )
        .bind(kind)
        .bind(name)
        .execute(&mut *transaction)
        .await
        .context("count the item use")?;
        if let Some(thread_id) = thread_id {
            sqlx::query(
                "INSERT INTO thread_item_usage (thread_id, kind, name, uses) VALUES (?, ?, ?, 1)
                 ON CONFLICT (thread_id, kind, name) DO UPDATE SET uses = uses + 1",
            )
            .bind(thread_id)
            .bind(kind)
            .bind(name)
            .execute(&mut *transaction)
            .await
            .context("count the item use in the thread")?;
        }
        transaction.commit().await.context("commit item use")?;
        Ok(())
    }

    /// Every counted item; `thread_id` fills the per-thread counts, and without it
    /// they stay zero.
    pub async fn item_usage(&self, thread_id: Option<&str>) -> Result<Vec<ItemUsage>> {
        let rows = sqlx::query(
            "SELECT i.kind, i.name, i.uses_total,
                    COALESCE(t.uses, 0) AS uses_in_chat
             FROM item_usage i
             LEFT JOIN thread_item_usage t
               ON t.kind = i.kind AND t.name = i.name AND t.thread_id = ?
             ORDER BY i.kind, i.name",
        )
        .bind(thread_id)
        .fetch_all(&self.pool)
        .await
        .context("read item usage")?;
        Ok(rows
            .iter()
            .map(|row| ItemUsage {
                kind: row.get("kind"),
                name: row.get("name"),
                uses_total: row.get::<i64, _>("uses_total") as u64,
                uses_in_chat: row.get::<i64, _>("uses_in_chat") as u64,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn usage_report_includes_older_sessions_and_counts_missing_prices() {
        let path = crate::testing::temp_dir("usage_report").join("state.db");
        let state = State::open(&path).await.unwrap();
        state.create_thread("saved", "tui").await.unwrap();
        // Two calls in the old format and one explicitly free call the next day.
        for (at, provider, cost) in [
            (1, None, Some(350)),
            (2, None, None),
            (86_400_100, Some("local"), Some(0)),
        ] {
            sqlx::query(
                "INSERT INTO model_usage
              (thread_id, purpose, model, through_sequence, prompt_tokens, cached_prompt_tokens,
               completion_tokens, reasoning_tokens, created_at, provider, cost_micro_usd)
               VALUES ('saved', 'answer', 'org/model', 1, 10, 2, 4, 1, ?, ?, ?)",
            )
            .bind(at)
            .bind(provider)
            .bind(cost)
            .execute(&state.pool)
            .await
            .unwrap();
        }
        state.close().await;
        let reopened = State::open(&path).await.unwrap();
        reopened
            .create_agent_thread("child", "saved", "general", "A")
            .await
            .unwrap();
        sqlx::query("UPDATE model_usage SET thread_id='child' WHERE created_at=2")
            .execute(&reopened.pool)
            .await
            .unwrap();
        let table = reopened.model_usage(0).await.unwrap();
        assert_eq!((table.chats, table.models.len()), (1, 2));
        let m = table.models.iter().find(|m| m.provider.is_none()).unwrap();
        assert_eq!((m.chats, m.calls, m.input, m.output), (1, 2, 20, 8));
        assert_eq!(
            reopened.model_usage(86_400_000).await.unwrap().models.len(),
            1
        );
        let buckets = reopened.usage_buckets(0).await.unwrap();
        assert_eq!(buckets.len(), 2);
        let old = &buckets[0];
        assert_eq!(old.day_ms, 0);
        assert_eq!(old.provider, None);
        assert_eq!(old.model, "org/model");
        assert_eq!(
            (old.calls, old.unpriced_calls, old.cost_micro_usd),
            (2, 1, 350)
        );
        assert_eq!((old.prompt_tokens, old.completion_tokens), (20, 8));
        let recent = reopened.usage_buckets(86_400_000).await.unwrap();
        assert_eq!(recent, buckets[1..]);
        assert_eq!(recent[0].provider.as_deref(), Some("local"));
        assert_eq!((recent[0].cost_micro_usd, recent[0].unpriced_calls), (0, 0));
    }

    #[tokio::test]
    async fn the_counts_survive_and_split_by_thread() {
        let path = crate::testing::temp_dir("item_usage").join("state.db");
        let state = State::open(&path).await.unwrap();
        state.create_thread("one", "tui").await.unwrap();
        state.create_thread("two", "tui").await.unwrap();

        state
            .record_item_use(Some("one"), "skill", "debugging")
            .await
            .unwrap();
        state
            .record_item_use(Some("two"), "skill", "debugging")
            .await
            .unwrap();
        state
            .record_item_use(Some("one"), "skill", "debugging")
            .await
            .unwrap();
        state
            .record_item_use(Some("two"), "mcp tool", "srv__echo")
            .await
            .unwrap();
        // A use outside any thread counts to the total only.
        state
            .record_item_use(None, "skill", "debugging")
            .await
            .unwrap();

        let one = state.item_usage(Some("one")).await.unwrap();
        let debugging = one.iter().find(|usage| usage.name == "debugging").unwrap();
        // three uses in threads plus the one outside any thread.
        assert_eq!(debugging.uses_total, 4);
        assert_eq!(debugging.uses_in_chat, 2);
        assert_eq!(
            one.iter()
                .find(|u| u.name == "srv__echo")
                .unwrap()
                .uses_in_chat,
            0
        );

        let two = state.item_usage(Some("two")).await.unwrap();
        assert_eq!(
            two.iter()
                .find(|u| u.name == "debugging")
                .unwrap()
                .uses_in_chat,
            1
        );

        state.close().await;
        // Reopen the file: the counts are durable, not in-memory.
        let reopened = State::open(&path).await.unwrap();
        let all = reopened.item_usage(None).await.unwrap();
        assert_eq!(
            all.iter()
                .find(|usage| usage.name == "debugging")
                .unwrap()
                .uses_total,
            4
        );
    }
}
