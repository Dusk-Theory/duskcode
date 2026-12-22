//! Screenshot scenarios for providers.

use super::*;

pub(super) fn connection(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    use dusk_protocol::{
        client::{MissingPlugin, PluginKind, SignIn},
        config::ProviderKind,
        plugin::{KindAuth, KindSpec},
    };
    let kind = |id: &str, plugin: &str, title: &str, about: &str, auth| PluginKind {
        id: id.into(),
        plugin: plugin.into(),
        spec: KindSpec {
            title: title.into(),
            about: about.into(),
            api: ProviderKind::Responses,
            base_url: "https://api.example.com/v1".into(),
            auth,
            key_url: Some("https://example.com/keys".into()),
            usage_url: None,
            account: false,
        },
        sign_in: match value {
            "connect-waiting" => SignIn::Waiting,
            _ => SignIn::SignedOut,
        },
    };
    ws.status.plugin_kinds = vec![
        kind(
            "chatgpt",
            "openai",
            "ChatGPT",
            "The models of your ChatGPT plan",
            KindAuth::SignIn,
        ),
        kind("openrouter", "openrouter", "OpenRouter", "", KindAuth::Key),
    ];
    ws.status.missing_plugins = vec![MissingPlugin {
        plugin: Some("openai".into()),
        notice: "Install the OpenAI plugin from the Workshop to keep using your ChatGPT account"
            .into(),
        providers: vec!["chatgpt".into()],
    }];
    cx.notify();
}
pub(super) fn providers(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::model::ProviderStatus;
    ws.providers = ["chatgpt", "openrouter"]
        .into_iter()
        .map(|name| ProviderStatus {
            name: name.into(),
            kind: Default::default(),
            models: Ok(Vec::new()),
            balance: None,
            limits: None,
            enabled: true,
            failure: None,
            hidden: Vec::new(),
        })
        .collect();
    cx.notify();
}
pub(super) fn models(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::model::{Model, ProviderStatus};
    let model = |id: &str| Model {
        id: id.into(),
        context_window: None,
        max_output: None,
    };
    let names = [
        "gpt-5.6-luna",
        "gpt-5.7-nova",
        "gpt-5.8-vega",
        "gpt-6.1-sol",
        "gpt-6.2-rigel",
        "gpt-6-sol",
        "gpt-6.3-atlas",
    ];
    // A second provider with a long list, and a hidden model in each, for the
    // search and the switches of the settings.
    let routed = [
        "deepseek/deepseek-v4-pro",
        "deepseek/deepseek-v4-flash",
        "qwen/qwen3.5-plus",
        "deepseek/deepseek-v4",
        "deepseek/deepseek-r2",
        "google/gemini-3-pro",
        "google/gemini-3-flash",
        "meta/llama-5-70b",
        "mistral/mistral-large-3",
        "moonshot/kimi-k3",
        "qwen/qwen3.5-coder",
        "qwen/qwen3.5-max",
        "x-ai/grok-5",
        "z-ai/glm-5",
    ];
    ws.providers = vec![
        ProviderStatus {
            name: "chatgpt".into(),
            kind: dusk_protocol::config::ProviderKind::Responses,
            models: Ok(names.into_iter().map(model).collect()),
            balance: None,
            limits: None,
            enabled: true,
            failure: None,
            hidden: vec!["gpt-5.6-luna".into()],
        },
        ProviderStatus {
            name: "openrouter".into(),
            kind: Default::default(),
            models: Ok(routed.into_iter().map(model).collect()),
            balance: None,
            limits: None,
            enabled: true,
            failure: None,
            hidden: vec!["meta/llama-5-70b".into(), "x-ai/grok-5".into()],
        },
    ];
    ws.status.model = Some("chatgpt/gpt-6.1-sol".into());
    ws.status.effort = Some(dusk_protocol::model::Effort::Medium);
    cx.notify();
}
pub(super) fn tiers(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::config::TierState;
    use dusk_protocol::model::{Model, ProviderStatus};
    let provider = |name: &str, ids: &[&str]| ProviderStatus {
        name: name.into(),
        kind: Default::default(),
        models: Ok(ids
            .iter()
            .map(|id| Model {
                id: (*id).into(),
                context_window: None,
                max_output: None,
            })
            .collect()),
        balance: None,
        limits: None,
        enabled: true,
        failure: None,
        hidden: Vec::new(),
    };
    ws.providers = vec![
        provider("chatgpt", &["gpt-5.5", "gpt-6.1-sol", "gpt-6.2-rigel"]),
        provider(
            "openrouter",
            &["deepseek-v4-pro", "deepseek-v4-flash", "qwen3.5-plus"],
        ),
    ];
    ws.status.model = Some("chatgpt/gpt-5.5".into());
    let tiers = &mut ws.status.model_tiers;
    tiers.strong = TierState {
        chosen: Some("openrouter/deepseek-v4-pro".into()),
        missing: false,
    };
    tiers.default = TierState::default();
    tiers.weak = TierState {
        chosen: Some("local/qwen-coder-7b".into()),
        missing: true,
    };
    cx.notify();
}
