# Finding your way around Dusk Code

Start with the behavior you want to change. Paths below are relative to [projects](../projects).

## Follow a chat request

1. A client edits the draft. Shared input rules live in [clients/shared/src/composer](../projects/clients/shared/src/composer). Each client owns its widgets and key bindings.
2. [protocol/src/client](../projects/protocol/src/client) defines the request, reply and events. [server/src](../projects/server/src) transports them over a local socket or a web connection.
3. [core/src/client](../projects/core/src/client) connects clients to the hub. The scope limits what a client can request. The handlers in `serve` dispatch the request.
4. [core/src/runtime](../projects/core/src/runtime) selects the persistent or temporary workspace and launches or resumes a thread. Its `api` directory groups methods on the running instance by caller operation.
5. [core/src/agent](../projects/core/src/agent) runs the turn, prepares context and calls models and tools. [core/src/modes](../projects/core/src/modes) coordinates team work and decides how approvals are handled.
6. [core/src/state](../projects/core/src/state) records the result. Clients use the resulting events to update their views.

## Where a change belongs

| Change | Directory under `projects/` |
| --- | --- |
| Startup, shutdown, temporary workspaces, long-running jobs | `core/src/runtime/{start.rs,temporary.rs,jobs}` |
| Launch, lock, resume or stop a thread | `core/src/runtime/thread` |
| Agent turn, inbox, model calls, retry and repetition checks | `core/src/agent/{execution,messages,model_call,repeats}` |
| Context, compaction, project instructions, goals | `core/src/agent/{conversation,compaction,project_context,goals}` |
| Model discovery, selection and sizes | `core/src/agent/model` |
| Team coordination and tool approval decisions | `core/src/modes/{team,access}` |
| Editable modes, agent definitions and skills | `core/src/catalog/{prompts,nodes}` |
| Agent phase transitions | `core/src/state/agents/phases.rs` |
| Plugin process isolation on Linux and macOS | `core/src/platform/isolation` |
| Shell selection and login PATH | `core/src/platform/shell` |
| Local sockets, browser sessions and plugin connections | `server/src/{local,web,interface}` |
| Chat files used by web and plugin interfaces | `server/src/media` |
| Shared palettes, role grouping and activity labels | `clients/shared/src/{theme,agents}` |
| Diagram geometry and team page layout | `clients/shared/src/{diagram,team_layout}` |
| Desktop connection and screens | `clients/desktop/src/{connection.rs,pages}` |
| Browser chat, drafts, forks, sidebar and connection state | `clients/browser/src/state` |
| Terminal event loop and runnable code blocks | `clients/terminal/src/session/{event_loop.rs,code_blocks.rs}` |
| Evaluation runner and task fixtures | `evals/src/run` and `evals/tasks` |

### Access and process isolation

The arbiter in [modes/access](../projects/core/src/modes/access) decides whether a tool request can proceed.
[Platform isolation](../projects/core/src/platform/isolation) applies operating system restrictions to plugin processes.
Changing the approval policy must leave those process boundaries intact. The shell's `login_path`
module recovers the executable search path from a login shell.

### Protocol and presentation

[Protocol domains](../projects/protocol/src/lib.rs) group data by what travels between processes.
For example, `agent::AgentPhase` describes a value clients receive. The core controls phase transitions.
Task dependency waves and diagram traversal have shared semantics for scheduling or transcripts.
Pixel positions, colors, keyboard edits and activity labels belong to [dusk_client_ui](../projects/clients/shared/src/lib.rs).
That crate depends on the protocol and works without a core runtime or window toolkit.

Rust callers moving from the old layout should import `RoleGroup` and `AgentActivity` from
`dusk_client_ui::agents` in place of `Zone` and `Doing`. Use `dusk_client_ui::composer` for
list edits and skill completion, and `dusk_client_ui::theme` for palette lookup.

### Adding a module

Keep a single concept in one file. When it develops independent parts, give it a directory,
describe its responsibility in `mod.rs`, and expose its public types there. Group tests with
the code they exercise. A UI shared by two clients can reuse presentation rules without adding
a dependency from the core or server to a client. A new wire field belongs in its protocol
domain and needs a schema check.

## Client guide

### Desktop

Follow the view that owns the interaction. Paths in this table start at
[projects/clients/desktop/src](../projects/clients/desktop/src).

| Task | Start here | Related parts |
| --- | --- | --- |
| Change where a page opens | [workspace/navigation.rs](../projects/clients/desktop/src/workspace/navigation.rs) | `render.rs` draws the frame, `keys.rs` dispatches shortcuts, `events.rs` receives changes |
| Add a right panel section | [columns/inspector](../projects/clients/desktop/src/columns/inspector) | `sections.rs` supplies headings and summaries, `stack.rs` lays out rows, `navigation.rs` handles visibility and refresh |
| Show a team | [columns/inspector/team.rs](../projects/clients/desktop/src/columns/inspector/team.rs) | The full page lives in `pages/team`. The chat and inspector share `waves` for progress and task details |
| Change the terminal | [columns/terminal](../projects/clients/desktop/src/columns/terminal) | `sessions.rs` owns tabs and delivery, `input.rs` handles events, `keys.rs` encodes keys, `resize.rs` fits the grid |
| Change how a message looks | [pages/chat/messages/row](../projects/clients/desktop/src/pages/chat/messages/row) | `bubble.rs` measures user text, `rollback.rs` handles reverting a turn. Dialogs live in `modal/message_actions.rs` |
| Change folded work history | [pages/chat/messages/turn/activity](../projects/clients/desktop/src/pages/chat/messages/turn/activity) | `text.rs` renders reports and selectable text, `disclosure.rs` handles expansion |
| Edit model settings | [pages/settings/models](../projects/clients/desktop/src/pages/settings/models) | Default model and agent tiers share the picker. The live chat menu lives in `pages/chat/bar/model_menu` |
| Change browser access from desktop | [pages/settings/web.rs](../projects/clients/desktop/src/pages/settings/web.rs) | Start, stop, network visibility, write access and undo |
| Edit a scheduled task | [pages/schedules/editor](../projects/clients/desktop/src/pages/schedules/editor) | `calendar.rs` and `pickers.rs` supply controls, `draft.rs` validates the result |
| Change Workshop behavior | [pages/customize/plugins/workshop](../projects/clients/desktop/src/pages/customize/plugins/workshop) | `navigation.rs` loads and switches views, `install.rs` handles confirmations and writes, `reports.rs` renders results |
| Change an installed item | [modal/detail](../projects/clients/desktop/src/modal/detail) | `skill.rs` renders instructions, `pentacore.rs` opens memory controls, `actions.rs` handles item operations |
| Switch the desktop interface | [interface/picker](../projects/clients/desktop/src/interface/picker) | `view.rs` draws the choices and `selection.rs` applies them. Plugin-provided interactive screens live in `plugins/view/screen.rs` |
| Tune visual effects | [effects](../projects/clients/desktop/src/effects) | Sky, fog, fireflies and shaders. The reusable agent mascot has its own animation and canvas drawing in [ui/mascot](../projects/clients/desktop/src/ui/mascot) |
| Capture a development scenario | [dev/screenshot](../projects/clients/desktop/src/dev/screenshot) | Enable the `screenshot` feature. Script dispatch lives in `actions.rs`, chat fixtures in `dev/chat/fixtures`, and the offline catalog in `dev/store` |

### Browser and terminal

The [web transcript](../projects/clients/browser/src/chat/transcript/blocks) separates stable row
grouping from DOM measurements and scroll anchoring. Change `grouping.rs` for which items
belong to a turn, `folding.rs` for transitions, and `messages.rs`, `turns.rs` or `cards.rs`
for the presentation of a specific row.

The [terminal transcript](../projects/clients/terminal/src/app/thread/transcript) projects
log changes into entries in `projection.rs`. Its `folding.rs` controls visibility and
keyboard navigation. [Panel keys](../projects/clients/terminal/src/app/keys/panels) dispatch
to separate connection, model and plugin handlers. The [terminal layout tests](../projects/clients/terminal/src/ui/tests)
share a size matrix and screen fixtures across approval, agent and diff scenarios.

Shared diagram geometry lives in [clients/shared/src/diagram/layered](../projects/clients/shared/src/diagram/layered).
Node spacing belongs in `placement.rs` and edge paths and labels in `curves.rs`.

## Directory map

Run `scripts/structure-map.sh` to refresh this section or pass a crate path such as
`clients/shared` for one subtree. Counts include Rust files in subdirectories.

### protocol

```
catalog/  (6)
client/  (23)
  command/  (2)
  hello/  (3)
  request/  (10)
config/  (23)
  extension/  (3)
  provider/  (4)
  settings/  (4)
  voice/  (3)
model/  (11)
  provider/  (3)
  spend/  (3)
  stream/  (3)
plugin/  (20)
  contract/  (5)
  interface/  (5)
  workshop/  (7)
project/  (16)
  changes/  (4)
  graph/  (3)
  repo/  (3)
release/  (5)
system/  (5)
text/  (7)
  keys/  (3)
thread/  (67)
  block/  (12)
    diagram/  (5)
  context/  (3)
  display/  (2)
  message/  (6)
  offer/  (3)
  plan/  (3)
  run/  (5)
  team/  (7)
  transcript/  (17)
    log/  (8)
tools/  (12)
  call/  (4)
  question/  (3)
```

### core

```
agent/  (75)
  compaction/  (1)
  conversation/  (2)
  execution/  (23)
    checks/  (4)
    context/  (6)
    recovery/  (5)
  goals/  (5)
  messages/  (4)
  model/  (6)
  model_call/  (5)
  project_context/  (2)
  repeats/  (21)
    errors/  (4)
    tests/  (9)
  skill_nudge/  (3)
backup/  (15)
  archive/  (13)
    lock/  (4)
    restoring/  (4)
catalog/  (13)
  history/  (4)
  nodes/  (5)
  prompts/  (3)
client/  (49)
  handle/  (9)
  scope/  (5)
  serve/  (32)
    access/  (4)
    chat/  (7)
    project/  (6)
    setup/  (5)
    tests/  (4)
    window/  (3)
config/  (16)
  file/  (7)
  section/  (7)
init/  (6)
  logs/  (2)
mcp/  (4)
message/  (22)
  commands/  (12)
    client/  (5)
    thread/  (5)
  sources/  (7)
modes/  (43)
  access/  (3)
  team/  (39)
    branches/  (5)
    checks/  (6)
    members/  (7)
    messages/  (4)
    tests/  (13)
net/  (4)
platform/  (18)
  isolation/  (7)
    linux/  (4)
    macos/  (2)
  permissions/  (3)
  shell/  (3)
plugins/  (77)
  broker/  (5)
  contract/  (7)
  installed/  (5)
  interface/  (2)
  platform/  (5)
  process/  (3)
  store/  (40)
    connector/  (4)
    download/  (5)
    inspect/  (3)
    lists/  (5)
    provenance/  (3)
    skills/  (3)
    tests/  (15)
  ui/  (7)
    phone/  (2)
project/  (46)
  episodes/  (4)
    tests/  (2)
  folder/  (5)
  forge/  (11)
    pull/  (3)
    tracking/  (4)
  git/  (12)
    branch/  (3)
    call/  (3)
  graph/  (6)
  ledger/  (4)
providers/  (40)
  account/  (9)
    usage/  (6)
  anthropic/  (4)
  google/  (5)
  openai/  (4)
  output/  (3)
  transport/  (5)
release/  (15)
  files/  (5)
  updates/  (8)
runtime/  (76)
  api/  (25)
    catalog/  (4)
    plugins/  (1)
    provider/  (4)
    thread/  (7)
  jobs/  (3)
  thread/  (44)
    runner/  (37)
    tests/  (3)
secrets/  (6)
state/  (93)
  agents/  (5)
  archive/  (2)
  db/  (4)
  project/  (11)
    episodes/  (2)
    graph/  (6)
  thread/  (66)
    conversation/  (13)
    git/  (3)
    goal/  (3)
    ledger/  (3)
    settings/  (4)
    work/  (36)
terminal/  (5)
tools/  (108)
  agents/  (4)
  computer/  (23)
    actions/  (8)
    backend/  (5)
    overlay/  (3)
    screen/  (2)
  console/  (26)
    rerun/  (5)
    run/  (10)
    shape/  (7)
    terminal/  (2)
  files/  (8)
    graph/  (7)
  git/  (5)
    tests/  (2)
  harness/  (33)
    display/  (5)
    history/  (3)
    load_skill/  (1)
    memory/  (4)
    tasks/  (7)
    user/  (5)
    workshop/  (5)
voice/  (15)
  local/  (7)
```

### server

```
interface/  (6)
local/  (9)
  version/  (2)
media/  (3)
web/  (8)
  auth/  (4)
```

### clients/shared

```
agents/  (3)
composer/  (3)
diagram/  (10)
  layered/  (3)
team_layout/  (5)
theme/  (6)
  catalog/  (4)
```

### clients/terminal

```
app/  (79)
  composer/  (7)
  keys/  (20)
    chats/  (4)
    folders/  (5)
    panels/  (6)
  panels/  (27)
    agents/  (2)
    chats/  (4)
    folders/  (5)
    settings/  (10)
    workshop/  (2)
  tabs/  (3)
  thread/  (14)
    transcript/  (8)
cli/  (8)
host/  (4)
screensaver/  (12)
  scenes/  (6)
session/  (29)
  actions/  (17)
    chats/  (2)
    folders/  (4)
    settings/  (2)
    store/  (2)
  tabs/  (2)
  thread/  (2)
ui/  (90)
  sidebar/  (7)
  tests/  (6)
  text/  (7)
  thread/  (23)
    input/  (9)
    transcript/  (10)
  windows/  (42)
    panels/  (34)
    settings/  (6)
```

### clients/desktop

```
columns/  (41)
  inspector/  (23)
    git/  (4)
    overview/  (3)
    plan/  (2)
  sidebar/  (5)
  terminal/  (7)
  topbar/  (2)
dev/  (29)
  chat/  (11)
    fixtures/  (4)
  screenshot/  (9)
  store/  (4)
  team/  (2)
effects/  (7)
  shaders/  (2)
  sky/  (2)
interface/  (9)
  picker/  (4)
modal/  (22)
  arbiter/  (2)
  detail/  (4)
  subagents/  (5)
  viewers/  (4)
pages/  (214)
  archive/  (2)
  artifacts/  (3)
  chat/  (100)
    activity/  (4)
    audio/  (4)
    bar/  (11)
    composer/  (11)
    dictation/  (3)
    dock/  (4)
    markdown/  (7)
    messages/  (40)
    navigation/  (4)
    transcript/  (1)
    waiting/  (4)
  customize/  (32)
    plugins/  (26)
  file/  (2)
  review/  (4)
  schedules/  (6)
    editor/  (4)
  settings/  (46)
    about_me/  (3)
    ai/  (6)
    behavior/  (8)
    models/  (3)
    permissions/  (3)
    program/  (4)
    providers/  (10)
    search/  (3)
  team/  (10)
    layers/  (4)
    waves/  (3)
  welcome/  (7)
platform/  (8)
plugins/  (12)
  view/  (5)
ui/  (27)
  mascot/  (3)
  motion/  (5)
  theme/  (2)
  widgets/  (7)
workspace/  (8)
```

### clients/browser

```
api/  (10)
auth/  (2)
chat/  (52)
  composer/  (7)
  data/  (2)
  inspector/  (10)
  shown/  (5)
  strips/  (5)
  text/  (5)
  transcript/  (14)
    blocks/  (9)
columns/  (4)
dev/  (1)
pages/  (52)
  customize/  (20)
    workshop/  (12)
  settings/  (22)
    agent/  (6)
    app/  (5)
    safety/  (4)
    workspace/  (4)
  welcome/  (4)
state/  (6)
ui/  (9)
```

### evals

```
run/  (3)
```
