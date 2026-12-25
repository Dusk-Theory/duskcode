//! Optional background layers. One frame in flight per window, no device until requested.
mod gpu;
use crate::{
    ui::{
        Reported, Type,
        controls::{self, Fit, Height},
        theme, widgets,
    },
    workspace::Workspace,
};
use gpui_kit::{
    component::{
        ActiveTheme,
        button::Button,
        input::{Textarea, TextareaState},
    },
    *,
};
use std::{
    cell::RefCell,
    sync::Arc,
    time::{Duration, Instant},
};
const AURORA: &str = include_str!("aurora.wgsl");
const ORBIT: &str = include_str!("orbit.wgsl");
const GLSL: &str = include_str!("haze.glsl");

#[derive(Default)]
struct Player {
    engine: Arc<parking_lot::Mutex<Option<gpu::Engine>>>,
    pending: bool,
    source: String,
    size: (u32, u32),
    last: Option<Instant>,
    error: Option<String>,
    frame: Option<Arc<RenderImage>>,
    retired: Option<Arc<RenderImage>>,
}
pub struct Studio {
    editor: Entity<TextareaState>,
    expanded: bool,
    preview: Option<String>,
    start: Instant,
    play: RefCell<Player>,
}
impl Studio {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let mut code = theme::prefs(cx).shader_code.clone();
        if code.is_empty() {
            code = AURORA.into();
        }
        Self {
            editor: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(6, 14)
                    .default_value(code)
            }),
            expanded: false,
            preview: None,
            start: Instant::now(),
            play: RefCell::default(),
        }
    }
}
pub fn layer(
    ws: &Workspace,
    target: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    let studio = &ws.shaders;
    let prefs = theme::prefs(cx);
    if target != "Preview"
        && studio.preview.is_some()
        && ws.center == crate::workspace::Center::Settings
        && ws.settings_page == crate::pages::settings::SettingsPage::Appearance
    {
        return None;
    }
    let (source, w, h, opacity) = match target {
        "Preview" => (studio.preview.as_ref()?, 512., 144., 1.),
        _ if prefs.shader_target != target => return None,
        "Sky" => (&prefs.shader_code, 640., 64., 1.),
        "Chat" => (&prefs.shader_code, 512., 320., 0.18),
        "Terminal" => (&prefs.shader_code, 512., 192., 0.16),
        _ => return None,
    };
    let fps = prefs.shader_fps.clamp(5, 30);
    let mut p = studio.play.borrow_mut();
    if let Some(old) = p.retired.take() {
        let _ = window.drop_image(old);
    }
    if p.source != *source || p.size != (w as u32, h as u32) {
        if p.pending {
            return None;
        }
        if let Some(old) = p.frame.take() {
            let _ = window.drop_image(old);
        }
        p.source.clone_from(source);
        p.size = (w as u32, h as u32);
        p.error = None;
        p.last = None;
    }
    if p.error.is_some() {
        return None;
    }
    let animate = !cx.reduce_motion() && window.is_window_active() && window.is_visible();
    if !p.pending
        && (p.last.is_none()
            || (animate
                && p.last
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(1000 / u64::from(fps)))))
    {
        let mouse = window.mouse_position();
        let size = window.viewport_size();
        let chat = ws.shown_chat();
        let (used, limit) = chat.and_then(|c| c.tokens).unwrap_or_default();
        let rate = ws
            .shown
            .as_ref()
            .and_then(|id| ws.rates.get(id))
            .copied()
            .unwrap_or_default();
        let params = [
            w,
            h,
            studio.start.elapsed().as_secs_f32(),
            theme::palette(cx).dark as u8 as f32,
            mouse.x / size.width.max(px(1.)),
            mouse.y / size.height.max(px(1.)),
            chat.is_some_and(|c| c.working) as u8 as f32,
            chat.map_or(0, |c| c.agents.values().filter(|a| a.working()).count()) as f32,
            rate as f32,
            used as f32 / limit.max(1) as f32,
            0.,
            0.,
        ];
        let engine = p.engine.clone();
        let code = source.clone();
        p.pending = true;
        p.last = Some(Instant::now());
        let task = cx.background_spawn(async move {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut device = engine.lock();
                if device.is_none() {
                    *device = Some(gpu::Engine::new()?);
                }
                device.as_mut().unwrap().frame(&code, params)
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Graphics backend unavailable")))
        });
        cx.spawn(async move |ws, cx| {
            let result = task.await;
            let _ = ws.update(cx, |ws, cx| {
                let mut p = ws.shaders.play.borrow_mut();
                p.pending = false;
                match result {
                    Ok(frame) => {
                        p.retired = p
                            .frame
                            .replace(Arc::new(RenderImage::new(vec![image::Frame::new(frame)])))
                    }
                    Err(err) => p.error = Some(err.to_string().chars().take(400).collect()),
                }
                cx.notify();
            });
        })
        .detach();
    } else if animate && !p.pending {
        crate::ui::looping::ask_redraw(60 / fps, window, cx);
    }
    let frame = p.frame.clone()?;
    Some(
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .opacity(opacity)
            .child(
                img(ImageSource::Render(frame))
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            ),
    )
}
pub fn editor(ws: &Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let studio = &ws.shaders;
    let active = theme::prefs(cx).shader_target.clone();
    let mut panel = div().flex().flex_col().gap_3().child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .body()
                    .child(crate::i18n::UI_BACKGROUND_SHADER.get()),
            )
            .child(widgets::muted(
                if active.is_empty() {
                    "Off".to_string()
                } else {
                    active.clone()
                },
                cx,
            ))
            .child(
                Button::new("shader-editor")
                    .fit(Height::Form)
                    .label(if studio.expanded { "Close" } else { "Edit" })
                    .on_press(
                        "settings.shader",
                        cx.listener(|ws, _, _, cx| {
                            ws.shaders.expanded = !ws.shaders.expanded;
                            ws.shaders.preview = None;
                            cx.notify();
                        }),
                    ),
            ),
    );
    if !studio.expanded {
        return panel;
    }
    let mut presets = div().flex().flex_wrap().items_center().gap_2();
    for (name, code) in [("Aurora", AURORA), ("Orbit", ORBIT), ("Haze · GLSL", GLSL)] {
        presets = presets.child(Button::new(name).fit(Height::Form).label(name).on_press(
            "settings.shader",
            cx.listener(move |ws, _, window, cx| {
                ws.shaders
                    .editor
                    .update(cx, |s, cx| s.set_value(code, window, cx));
                ws.shaders.preview = Some(code.into());
                cx.notify();
            }),
        ));
    }
    presets = presets.child(div().flex_1());
    for (label, fps) in [("10 fps", 10), ("20 fps", 20), ("30 fps", 30)] {
        presets = presets.child(
            controls::choice(
                Button::new(label).compact(),
                theme::prefs(cx).shader_fps == fps,
                cx,
            )
            .label(label)
            .on_press(
                "settings.shader",
                cx.listener(move |_, _, _, cx| theme::change(cx, |p| p.shader_fps = fps)),
            ),
        );
    }
    let mut actions = div().flex().flex_wrap().gap_2().child(
        Button::new("preview-shader")
            .fit(Height::Form)
            .label(crate::i18n::UI_PREVIEW.get())
            .on_press(
                "settings.shader",
                cx.listener(|ws, _, _, cx| {
                    ws.shaders.preview = Some(ws.shaders.editor.read(cx).value().to_string());
                    ws.shaders.play.borrow_mut().error = None;
                    cx.notify();
                }),
            ),
    );
    let preview = layer(ws, "Preview", window, cx);
    let player = studio.play.borrow();
    let valid = preview.is_some() && player.source == studio.editor.read(cx).value().as_str();
    for (name, target) in [
        ("Off", ""),
        ("Sky", "Sky"),
        ("Chat", "Chat"),
        ("Terminal", "Terminal"),
    ] {
        if !valid && !target.is_empty() {
            continue;
        }
        actions = actions.child(
            controls::choice(Button::new(name).fit(Height::Form), active == target, cx)
                .label(name)
                .on_press(
                    "settings.shader",
                    cx.listener(move |ws, _, _, cx| {
                        let code = ws.shaders.editor.read(cx).value().to_string();
                        if !target.is_empty() && !valid {
                            ws.shaders.preview = Some(code);
                            cx.notify();
                            return;
                        }
                        theme::change(cx, |prefs| {
                            prefs.shader_target = target.into();
                            if !target.is_empty() {
                                prefs.shader_code = code;
                            }
                        });
                        ws.shaders.preview = None;
                        cx.notify();
                    }),
                ),
        );
    }
    panel=panel.child(presets).child(widgets::muted("Use trusted WGSL or GLSL only. Preview edits before selecting a surface. Sky appears during work.",cx))
    .child(div().font_family(cx.theme().mono_font_family.clone()).child(Textarea::new(&studio.editor))).child(actions);
    if let Some(error) = &player.error {
        return panel.child(
            div()
                .small()
                .text_color(cx.theme().danger)
                .child(error.clone()),
        );
    }
    if let Some(image) = preview {
        panel = panel.child(
            div()
                .relative()
                .h(px(112.))
                .overflow_hidden()
                .rounded_lg()
                .child(image),
        );
    }
    panel
}
