//! `fake=diagrams`: a chat with a diagram of each kind, made-up data only, to look at
//! them without a model, each read from a `draw_diagram` call as a chat reads it; `fake=diagram-KIND` shows just the one (`flow`, `architecture`,
//! `sequence`, `timeline`, `tree`, `state`).

use dusk_protocol::{
    model::ToolCall,
    thread::{Block, DIAGRAM_TOOL},
};
use gpui_kit::*;

use crate::{
    pages::chat::transcript::{Item, Transcript},
    workspace::{Center, Workspace},
};

/// The diagrams, by name, as the model would give them to `draw_diagram`.
const DIAGRAMS: &str = include_str!("diagrams.json");

pub fn fake(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    let only = value.strip_prefix("diagram-");
    let samples: Vec<serde_json::Value> =
        serde_json::from_str(DIAGRAMS).expect("the made-up diagrams are JSON");
    let mut items = vec![Item::User {
        text: "Draw me how it fits together.".into(),
        sequence: Some(1),
        answered: Vec::new(),
    }];
    for sample in samples {
        let name = sample["name"].as_str().unwrap_or_default();
        if only.is_some_and(|only| only != name) {
            continue;
        }
        let call = ToolCall {
            id: name.to_owned(),
            name: DIAGRAM_TOOL.into(),
            arguments: sample["diagram"].clone(),
        };
        let block = Block::asked(&call).expect("a made-up diagram is within caps");
        items.push(Item::Assistant {
            text: format!("The {name}, as a diagram:"),
            reasoning: String::new(),
        });
        items.push(Item::Block(block));
    }
    let mut chat = Transcript::default();
    chat.extend(items, 0);
    ws.chats.insert("shot".into(), chat);
    ws.shown = Some("shot".into());
    ws.center = Center::Chat;
    // A home without a provider would show the welcome over the chat.
    ws.welcome.page = None;
    cx.notify();
}

pub fn panels(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    use serde_json::json;
    let panel = |fields| Item::Block(serde_json::from_value(json!({"panel":fields})).unwrap());
    let prose = |s: &str| Item::Assistant {
        text: s.into(),
        reasoning: String::new(),
    };
    let items = match value {
        "panels-cards" => vec![
            prose(
                "## Выбор хранилища\n\nДля настольного клиента я бы выбрал **SQLite**. Файл базы можно перенести вместе с проектом.",
            ),
            panel(
                json!({"layout":"cards","title":"Два варианта","items":[{"name":"SQLite","badge":"Local","tone":"success","detail":"Для одного устройства. Работает без отдельного сервера."},{"name":"PostgreSQL","badge":"Server","tone":"info","detail":"Для совместной работы и параллельной записи."}]}),
            ),
            panel(
                json!({"layout":"checklist","title":"Переход на новую схему","items":[{"name":"Создать резервную копию","done":true},{"name":"Запустить миграцию"},{"name":"Сравнить число записей"}]}),
            ),
        ],
        "panels-scroll" => vec![prose(
            &(1..80)
                .map(|i| format!("Line {i} • Select this text and keep going.\n\n"))
                .collect::<String>(),
        )],
        "panels-line" | "panels-bars" => vec![panel(
            json!({"layout":value.strip_prefix("panels-").unwrap(),"title":"Response time","unit":"ms","comparison":{"primary":"Before","secondary":"After","values":[24,21,32,28]},"items":[{"name":"Search","value":35},{"name":"Index","value":62},{"name":"Load","value":54},{"name":"Save","value":95}]}),
        )],
        "panels-text" => vec![prose(
            "# Как ускорить сборку\n\nБольше всего времени занимает **компиляция зависимостей**. Сохраняйте кэш между запусками.\n\n## Что проверить\n\n- Ключ кэша учитывает `Cargo.lock`.\n- Версия компилятора совпадает на всех машинах.\n\n> Повторный запуск показывает, сработал ли кэш.\n\n| Этап | До | После | Статус |\n|:--|--:|--:|:--|\n| Сборка | 84 с | 31 с | {{success: Быстрее}} |\n| Тесты | 12 с | 12 с | {{neutral: Без изменений}} |\n\n```bash\ncargo test --locked\n```",
        )],
        _ => vec![
            prose(
                "## Производительность сервиса\n\nНаибольший прирост дала **пакетная запись**. Пример со смоделированными данными.",
            ),
            panel(
                json!({"layout":value.strip_prefix("panels-").unwrap_or("line"),"title":"Запросов в секунду","items":[{"name":"Базовая версия","value":35},{"name":"Кэш","value":62},{"name":"Индексы","value":54},{"name":"Пакетная запись","value":95}]}),
            ),
        ],
    };
    let mut chat = Transcript::default();
    chat.extend(items, 0);
    ws.chats.insert("shot".into(), chat);
    ws.shown = Some("shot".into());
    ws.center = Center::Chat;
    ws.welcome.page = None;
    cx.notify();
}
