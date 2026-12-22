//! Provider discovery and retry policy for saved selections.
use super::selection::{Choice, ModelChoice};
use crate::runtime::Launcher;
use tracing::warn;

/// Chooses the first model that answers when none is chosen, and tells every chat that
/// had none. A model the user chooses meanwhile is kept: the revision guard drops this
/// pick.
pub(crate) async fn pick_if_empty(launcher: &Launcher) {
    let model = &launcher.model;
    let revision = model.revision();
    if model.current().is_some() {
        return;
    }
    match Choice::pick(&launcher.config.current(), None).await {
        Ok(choice) => {
            if model.set_if_empty_at_revision(choice.clone(), &revision) {
                model.fill_empty(&choice);
                launcher.announce_models().await;
            }
        }
        Err(error) => warn!("model discovery is unavailable: {error:#}"),
    }
}

/// Asks the saved model's provider for its sizes. A provider that is down or still
/// waiting for its key at the start is asked again, or the model would stay at the
/// unknown window until it is chosen anew.
pub(crate) async fn refresh_saved(model: &ModelChoice) -> anyhow::Result<Option<Choice>> {
    const TRIES: u32 = 5;
    const PAUSE: std::time::Duration = std::time::Duration::from_secs(20);
    let mut tries = 0;
    loop {
        let Some(saved) = model.current() else {
            return Ok(None);
        };
        tries += 1;
        match saved.refresh().await {
            Ok(metadata) => return Ok(model.refresh_model(&saved, metadata)),
            Err(error) if tries == TRIES => return Err(error),
            Err(_) => tokio::time::sleep(PAUSE).await,
        }
    }
}
