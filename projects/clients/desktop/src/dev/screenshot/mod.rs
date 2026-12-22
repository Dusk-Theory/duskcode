//! Development only (`--features screenshot`): with `DUSK_SHOTS` set, the window follows a
//! script and saves pictures of what it draws, rendered in memory, so no permission to
//! record the screen is needed. The script is steps separated by `;`:
//!
//! - `wait=MS`: let the core answer and the window draw;
//! - `project=N`, `thread=N`: choose the Nth project or chat of the lists;
//! - `center=chat|review|settings|customize|artifacts|schedules` (`connectors` still works); `review`: open the review page;
//! - `settings=PAGE` (appearance, llm, voice, image, video, chat, safety, me, notifications, vcs, memory,
//!   advanced, updates, usage), `shelf=NAME` (connectors, skills, plugins, tools, agents),
//!   `artifacts`: open the page as a click would, with its data;
//! - `modal=search|connect|project|schedule|agents|arbiter|whatsnew|none`, `right=all|lower`: open a window; unfold the right column, or only its lower modules;
//! - `screen=team|overview|git|files|plan`: open that module as the right column's screen
//!   (`screen=` goes back to the list);
//! - `file-hover`, `file-exit`: drag an external path over the center without submitting it.
//! - `fake=usage`: two illustrative model totals on the usage page.
//! - `fake=plans`: the shown chat's plan with three earlier plans, one finished, under it
//!   (after `screen=plan` and a wait, which read the real ones); `modal=plan-delete`,
//!   `modal=plan-delete-old`: the yes deleting the current plan or the old ones asks for;
//! - `detail=mcp|skill`: open the window of the first of those;
//! - with `DUSK_MASCOT=MS` in the environment every subagent's mascot is held that many
//!   milliseconds into its activity, so done and failed can be seen mid-motion;
//! - with `DUSK_SWAP=MS` in the environment a change of the working row's words is held
//!   that many milliseconds into its swap (`fake=activity-thinking`, then `-steps`);
//! - `chat`: show an empty chat that exists only in the window; with `DUSK_METEOR=MS` in
//!   the environment the sky holds a falling star that many milliseconds into its flight
//!   (`DUSK_METEOR_SMALL`: a small one, `DUSK_METEOR_LEFT`: a great one from the left);
//! - `fake=next`: a suggested next message in the shown chat's empty box, with its key hint;
//! - `fake=jobs`, `fake=jobs-open`: four background jobs in the Background tasks module,
//!   the failed one unfolded with `-open`;
//! - `fake=session`: background commands and agents at work and finished, files the chat
//!   made and a picture it showed, two branches and three pull requests, for the
//!   Background tasks, Outputs and Changes modules (after `right=all`); `fake=session-empty`
//!   clears them;
//! - `fake=sources`: five made-up sources in the side panel (after `right=all`);
//!   `modal=source-md|code|long|picture|binary`: one of them opened to read;
//! - `fake=agents`: eight subagents of different roles, one in each state of the mascot;
//!   `fake=agentchat`: open the chat of one, with a run of steps;
//! - `fake=tiers`: two providers with models and the subagent tiers set, unset and on a
//!   provider no longer connected, for `settings=llm` (after its models load);
//! - `fake=limits`: API rate limits; `fake=plan-limits|plan-unavailable`: ChatGPT plan usage;
//! - `fake=plugins`: about 200 made-up plugin parts of 60 plugins in the status (see
//!   `dev::plugins`); `plugins=menu`: open the menu of them; `plugins=search:TEXT`: type
//!   in its search; `plugins=open:PLUGIN/PART`: open a part with a made-up view, such as
//!   `ios-simulator/phone` (side dock, a phone), `notes/scratch` (bottom dock),
//!   `translator/translate` (window), `telegram/account` (Settings), `plugin-07/part-1`;
//!   `plugins=fold:right|bottom`: fold a dock away or back; `plugins=real:PLUGIN/PART`:
//!   open a part of a real plugin through the core; `plugins=height:PX`: set the bottom
//!   dock's height as a drag would; `plugins=notice:TEXT`: a plugin's note;
//! - `fake=store`: thirty made-up listings in the Workshop (see `dev::store`); `workshop`:
//!   show the Workshop; `workshop=install:NAME|remove:NAME`: its window that asks first;
//!   `workshop=busy:NAME|failed:NAME`: a row at work or after a failure;
//! - `fake=blocks|blocks-working|blocks-wait|blocks-decision`: a chat with a Flow, Checks and
//!   reply buttons, and a turn at work, waiting for the provider, waiting for the user;
//! - `fake=diagrams|diagram-KIND`: a chat with a diagram of each kind, or of one kind;
//! - `away=leave|finish|running|back`: the shown chat left for Settings, a turn of it that
//!   ends (or only starts) while away, the chat shown again with its "New" line;
//! - `fake=keys`: a chat with made-up keys, hidden; `fake=keys-show` shows one (see `dev::keys`);
//! - `fake=chat|chat-open`: a long chat with folded turns, steps, markdown, a picture, tasks
//!   and pins (see `dev::chat::fixtures`); `open=pins|plan|panel|done`: the pins drawer, the plan's rows,
//!   the composer's panel, the Todo's finished tasks (`open=finished`: the finished
//!   background tasks); `fake=todo-short`: its board cut to
//!   three open tasks; `fake=mcp`: five connectors, one of each state; `scroll=N`: the transcript from its Nth row;
//!   `fake=fold-N` (after `fake=chat`): the first turn's way held N % into its fold, as it
//!   folds when the turn ends at the end of the chat;
//! - `fake=team|team-ended`: after `fake=chat`, the chat leads a team of seven members on
//!   eight tasks, one in each status, running or ended on its steps (see `dev::team`);
//! - `fake=pulls`: four pull requests in Git, one of each state and checks, a chat of
//!   the chosen project in the sidebar with eight pull requests of its own (merged,
//!   closed, draft, open, one not read yet, which is not shown) under its icon, and a chat that links two of
//!   them, drawn as chips;
//! - `fake=forge-signin|forge-unserved`: the quiet line in Git when the forge asks to sign in,
//!   or no plugin serves the host;
//! - `fake=approval|approval-long|question`: put a request for approval (a long heredoc
//!   command for `approval-long`), or a question, in the shown chat;
//! - `fake=models`: the chatgpt provider with seven models and one in use, for the model
//!   menu; `fake=sentpicture`: a sent thumbnail; `fake=album`: mixed attachments and links;
//!   `viewer=picture`: the same picture large over the window;
//! - `picker=model|custom|mode|access|new|schedule` (`custom` the models with their `custom` section unfolded, `new` the models list of Settings > LLM, `schedule` the scheduled task's, after `modal=schedule`), `attach`, `menu=chat|path|delete|rename|run`:
//!   open a menu or window of the chat;
//! - `hover=X,Y`: move the pointer to a point of the window; `down=X,Y`, `move=X,Y`,
//!   `up=X,Y`: press the left button there, move with it held, let it go, as a click
//!   (`down` then `up`) or a drag (`down`, a few `move`, `up`) would;
//!   `press=X,Y` is `down` alone, for the pressed look;
//! - `fake=permissions[-fresh|-mixed|-granted|-linux]`: the Permissions list of a system in
//!   that state, for `settings=permissions` and the welcome's fifth page;
//!   `welcome=customize:` unfolds the freedom page's settings;
//! - `fake=connect|connect-waiting`: plugin kinds (a sign-in one, out in the browser with
//!   `-waiting`) and a provider waiting for a plugin; `connect=KIND[:ADDRESS]`: that kind
//!   chosen in the connect form, the address typed and checked;
//! - `fake=welcome`: no providers, so the chat page shows the welcome; `welcome=page:N`:
//!   its Nth page; `welcome=form`: the Model page; `welcome=address:URL`: type the address
//!   in it; `welcome=connected:NAME`: the Model page as after a connection;
//! - `key=tab tab cmd-k ...`: press keys one after another, as the keyboard would;
//! - `terminal`: show or hide the terminal panel; `run=COMMAND`: type the command in its
//!   shown shell, with Return; `select=ROW:FROM-TO`: cells of a row selected;
//! - `type=TEXT`: put the text in the message box; `idle=MIN`: as if left alone that long,
//!   for the mist;
//! - `theme=NAME`: Dusk, Light, Dark, "Solar Dusk", Eclipse; `sidebar=project|recent`: how
//!   the side panel lists the chats;
//! - `file=PATH[:LINE]`: open a file in the viewer;
//! - `size=WxH`: resize the window, as a drag of its edge would;
//! - `quiet`: hide the columns as the rail's moon does; `working=MIN`: a turn under way
//!   for that many minutes, for the header's sky;
//! - `wheel=X,Y,DY`: scroll DY pixels at a point (negative goes down);
//! - `shot=NAME`: save `DUSK_SHOT_DIR/NAME.png`; `quit`: end.

mod actions;
use actions::act;
mod agents;
mod conversation;
mod dialogs;
mod providers;
mod repository;
mod tasks;
mod usage;
use std::{path::PathBuf, time::Duration};

use gpui_kit::{component::input::InputState, *};

use crate::{
    modal::Modal,
    pages::{customize::Shelf, settings::SettingsPage},
    workspace::{Center, Picker, Workspace},
};

pub fn run(opened: (AnyWindowHandle, Entity<Workspace>), cx: &mut App) {
    let (window, workspace) = opened;
    let Ok(script) = std::env::var("DUSK_SHOTS") else {
        return;
    };
    let dir = PathBuf::from(std::env::var("DUSK_SHOT_DIR").unwrap_or_else(|_| ".".into()));
    let _ = std::fs::create_dir_all(&dir);
    cx.spawn(async move |cx| {
        for step in script.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let (name, value) = step.split_once('=').unwrap_or((step, ""));
            match name {
                "wait" => {
                    let ms = value.parse().unwrap_or(1000);
                    cx.background_executor()
                        .timer(Duration::from_millis(ms))
                        .await;
                }
                "shot" => {
                    // Linux GPUI lacks render_to_image. The smoke runner owns a private
                    // Xvfb display, including the nested Wayland compositor.
                    #[cfg(target_os = "linux")]
                    if let Some(frame) = std::env::var_os("DUSK_TEST_XVFB_FRAME") {
                        std::fs::copy(frame, dir.join(format!("{value}.xwd")))
                            .expect("copy test framebuffer");
                        continue;
                    }
                    let image = cx
                        .update_window(window, |_, window, cx| {
                            // The window may not be on screen, so it draws no frames of
                            // its own: draw the current state, then render that frame. A
                            // draw may ask for the next frame (the Workshop's grid does, once
                            // it has measured its page), so deliver those until none is left,
                            // as the platform's frame loop would.
                            for _ in 0..8 {
                                window.draw(cx).clear(cx);
                                if window.simulate_next_frame(cx) == 0 {
                                    break;
                                }
                            }
                            window.render_to_image()
                        })
                        .ok()
                        .and_then(Result::ok);
                    match image {
                        Some(image) => {
                            let path = dir.join(format!("{value}.png"));
                            if let Err(error) = image.save(&path) {
                                eprintln!("cannot save {}: {error}", path.display());
                            }
                        }
                        None => eprintln!("cannot render {value}"),
                    }
                }
                "key" => {
                    for key in value.split_whitespace() {
                        // The parser wants a name that lives forever; a development tool may
                        // leak one. The press runs outside any update of the workspace, as a
                        // real key does.
                        let key: &'static str = Box::leak(key.to_owned().into_boxed_str());
                        match Keystroke::parse(key).ok() {
                            Some(keystroke) => {
                                let _ = cx.update_window(window, |_, window, cx| {
                                    window.dispatch_keystroke(keystroke, cx);
                                });
                            }
                            None => eprintln!("no such key {key}"),
                        }
                    }
                }
                // The pointer moved to a point of the window, as the mouse would.
                "file-hover"|"file-exit"=>{
                    let _=cx.update_window(window,|_,window,cx|{
                        window.draw(cx).clear(cx);
                        let position=point(window.viewport_size().width*0.5,window.viewport_size().height*0.5);
                        if name=="file-exit"{
                            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Exited),cx);
                        }else{
                            let paths=ExternalPaths([PathBuf::from("sample.png")].into_iter().collect());
                            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered{position,paths}),cx);
                            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending{position}),cx);
                        }
                    });
                }
                "hover" => {
                    let at = value
                        .split_once(',')
                        .and_then(|(x, y)| Some(point(px(x.parse().ok()?), px(y.parse().ok()?))));
                    match at {
                        Some(position) => {
                            let _ = cx.update_window(window, |_, window, cx| {
                                window.dispatch_event(
                                    PlatformInput::MouseMove(MouseMoveEvent {
                                        position,
                                        pressed_button: None,
                                        modifiers: Modifiers::default(),
                                    }),
                                    cx,
                                );
                            });
                        }
                        None => eprintln!("hover=X,Y: {value}"),
                    }
                }
                // A turn of the wheel at a point, for what is below a scrolled window's fold.
                "wheel" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    let [x, y, dy] = parts[..] else {
                        eprintln!("wheel=X,Y,DY: {value}");
                        continue;
                    };
                    let event = PlatformInput::Scroll(ScrollEvent {
                        position: point(px(x), px(y)),
                        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                        ..Default::default()
                    });
                    let _ = cx.update_window(window, |_, window, cx| {
                        window.draw(cx).clear(cx);
                        window.dispatch_event(event, cx);
                    });
                }
                // The left button pressed, moved with it held, or let go at a point.
                "down" | "press" | "move" | "up" => {
                    let at = value
                        .split_once(',')
                        .and_then(|(x, y)| Some(point(px(x.parse().ok()?), px(y.parse().ok()?))));
                    let Some(position) = at else {
                        eprintln!("{name}=X,Y: {value}");
                        continue;
                    };
                    let event = match name {
                        "down" | "press" => PlatformInput::MouseDown(MouseDownEvent {
                            button: MouseButton::Left,
                            position,
                            modifiers: Modifiers::default(),
                            click_count: 1,
                            first_mouse: false,
                        }),
                        "move" => PlatformInput::MouseMove(MouseMoveEvent {
                            position,
                            pressed_button: Some(MouseButton::Left),
                            modifiers: Modifiers::default(),
                        }),
                        _ => PlatformInput::MouseUp(MouseUpEvent {
                            button: MouseButton::Left,
                            position,
                            modifiers: Modifiers::default(),
                            click_count: 1,
                        }),
                    };
                    let _ = cx.update_window(window, |_, window, cx| {
                        // The press is hit against the last frame, so draw the state now.
                        window.draw(cx).clear(cx);
                        window.dispatch_event(event, cx);
                    });
                }
                // Frames drawn back to back, as a mascot's ticks or a fast wheel ask for
                // them, and how long each took to build, lay out and paint.
                "frames" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    let (count, wheel) = match parts[..] {
                        [count] => (count as usize, None),
                        [count, x, y, dy] => (count as usize, Some((x, y, dy))),
                        _ => {
                            eprintln!("frames=N[,X,Y,DY]: {value}");
                            continue;
                        }
                    };
                    let mut took = Vec::with_capacity(count);
                    for _ in 0..count {
                        let workspace = workspace.clone();
                        let _ = cx.update_window(window, |_, window, cx| {
                            if let Some((x, y, dy)) = wheel {
                                window.dispatch_event(
                                    PlatformInput::Scroll(ScrollEvent {
                                        position: point(px(x), px(y)),
                                        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                                        ..Default::default()
                                    }),
                                    cx,
                                );
                            }
                            workspace.update(cx, |_, cx| cx.notify());
                            let start = std::time::Instant::now();
                            window.draw(cx).clear(cx);
                            took.push(start.elapsed());
                        });
                    }
                    took.sort();
                    if let (Some(first), Some(last)) = (took.first(), took.last()) {
                        let mean = took.iter().sum::<Duration>() / took.len() as u32;
                        // Frames past 8 ms miss a 120 Hz screen's refresh.
                        let slow = took.iter().filter(|took| took.as_millis() >= 8).count();
                        eprintln!(
                            "frames {value}: mean {mean:.2?}, median {:.2?}, p95 {:.2?}, min {first:.2?}, max {last:.2?}, {slow} over 8 ms",
                            took[took.len() / 2],
                            took[took.len() * 95 / 100]
                        );
                    }
                }
                "quit" => break,
                other => {
                    let (other, value) = (other.to_owned(), value.to_owned());
                    let workspace = workspace.clone();
                    let _ = cx.update_window(window, move |_, window, cx| {
                        workspace.update(cx, |ws, cx| act(ws, window, &other, &value, cx));
                    });
                }
            }
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// A small PNG for the picture-thumbnail and viewer shots: a soft gradient with a frame.
pub(super) fn demo_png() -> Vec<u8> {
    use image::{ImageFormat, RgbImage};
    let (w, h) = (640u32, 400u32);
    let mut image = RgbImage::from_fn(w, h, |x, y| {
        let r = 40 + (x * 120 / w) as u8;
        let g = 60 + (y * 120 / h) as u8;
        image::Rgb([r, g, 180])
    });
    for x in 0..w {
        for y in [0, 1, h - 2, h - 1] {
            image.put_pixel(x, y, image::Rgb([230, 230, 240]));
        }
    }
    for y in 0..h {
        for x in [0, 1, w - 2, w - 1] {
            image.put_pixel(x, y, image::Rgb([230, 230, 240]));
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    let _ = image.write_to(&mut bytes, ImageFormat::Png);
    bytes.into_inner()
}
