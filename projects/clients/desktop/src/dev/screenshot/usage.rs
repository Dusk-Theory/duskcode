//! Screenshot scenarios for usage.

use super::*;

pub(super) fn table(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::system::{ModelUsage, UsageTable};
    ws.usage_table = Some(UsageTable {
        skills: vec![],
        chats: 18,
        models: vec![
            ModelUsage {
                model: "muse-glimmer-1.5-30b-uncensored".into(),
                provider: Some("Example".into()),
                chats: 14,
                calls: 206,
                input: 1_242_014,
                output: 85_120,
            },
            ModelUsage {
                model: "local".into(),
                provider: Some("Local".into()),
                chats: 6,
                calls: 37,
                input: 201_043,
                output: 13_012,
            },
        ],
    });
    cx.notify();
}
pub(super) fn plan_limits(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::model::{PlanWindow, RateLimits};
    ws.status.usage_url = Some("https://chatgpt.com/codex/settings/usage".into());
    ws.status.model = Some("chatgpt/gpt-6.1-sol".into());
    ws.status.limits = Some(RateLimits {
        requests: None,
        tokens: None,
        plan: vec![
            PlanWindow {
                minutes: Some(300),
                used_percent: 22,
                resets_in: Some(7_800),
                ..PlanWindow::default()
            },
            PlanWindow {
                minutes: Some(10_080),
                used_percent: 64,
                resets_in: Some(259_200),
                ..PlanWindow::default()
            },
        ],
    });
    cx.notify();
}
pub(super) fn windows(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::model::{
        Balance, Model, PlanWindow, ProviderStatus, RateLimits, UsageUnit, WindowAmount,
        WindowKind, WindowSource,
    };
    let window = |kind, minutes, (used, limit, unit), resets_in| PlanWindow {
        minutes,
        used_percent: (used * 100 / limit) as u8,
        resets_in,
        kind: Some(kind),
        amount: Some(WindowAmount { used, limit, unit }),
        source: Some(WindowSource::Endpoint),
    };
    let nano = RateLimits {
        requests: None,
        tokens: None,
        plan: vec![
            window(
                WindowKind::Daily,
                Some(1_440),
                (620_000, 1_000_000, UsageUnit::Tokens),
                Some(5 * 3_600 + 40 * 60),
            ),
            window(
                WindowKind::Weekly,
                Some(10_080),
                (1_860_000, 6_000_000, UsageUnit::Tokens),
                Some(3 * 86_400 + 4 * 3_600),
            ),
            window(
                WindowKind::Daily,
                Some(1_440),
                (9, 10, UsageUnit::Images),
                Some(5 * 3_600 + 40 * 60),
            ),
        ],
    };
    let routed = RateLimits {
        plan: vec![window(
            WindowKind::Weekly,
            Some(10_080),
            (42_000, 50_000, UsageUnit::UsdCents),
            None,
        )],
        ..nano.clone()
    };
    let provider = |name: &str, balance: &str, limits: RateLimits| ProviderStatus {
        name: name.into(),
        kind: Default::default(),
        models: Ok(vec![Model {
            id: "zai-org/glm-5".into(),
            context_window: Some(200_000),
            max_output: None,
        }]),
        balance: Some(Ok(Balance {
            left: Some(balance.into()),
            currency: "USD".into(),
        })),
        limits: Some(limits),
        enabled: true,
        failure: None,
        hidden: Vec::new(),
    };
    ws.providers = vec![
        provider("nanogpt", "12.40", nano.clone()),
        provider("openrouter", "80.00", routed),
    ];
    ws.status.model = Some("nanogpt/zai-org/glm-5".into());
    ws.status.limits = Some(nano);
    cx.notify();
}
