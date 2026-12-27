//! Native, inert data views. Checklist marks live only in this window and send nothing.
use crate::{
    pages::chat::{markdown::marks, working::tabular},
    ui::{Reported, Type, radius},
    workspace::Workspace,
};
use dusk_protocol::thread::{Layout, Panel, Record, Tone};
use gpui_kit::{component::ActiveTheme, prelude::FluentBuilder, *};
use std::f32::consts::{FRAC_PI_2, TAU};

fn meter(fraction: f32, color: Hsla, cx: &App) -> Div {
    div()
        .h(px(6.))
        .w_full()
        .rounded_full()
        .bg(cx.theme().foreground.opacity(0.09))
        .child(
            div()
                .h_full()
                .rounded_full()
                .w(relative(fraction.clamp(0., 1.)))
                .bg(color),
        )
}

fn picture(
    i: &Record,
    wide: bool,
    surface: Hsla,
    id: SharedString,
    cx: &mut Context<Workspace>,
) -> Option<AnyElement> {
    let url = i.image.as_ref()?;
    Some(crate::pages::chat::messages::picture_menu::copy_menu(
        div()
            .id(id)
            .flex_none()
            .overflow_hidden()
            .rounded(px(radius::L))
            .bg(surface)
            .when(wide, |d| d.w_full().h(px(178.)))
            .when(!wide, |d| d.w(px(92.)).h(px(76.)))
            .child(
                img(SharedUri::from(url.to_string()))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            ),
        SharedUri::from(url.to_string()).into(),
        cx,
    ))
}

fn badge(i: &Record, cx: &App) -> Option<Div> {
    let label = i.badge.as_ref()?;
    let (fg, bg) = marks::colors(i.tone.unwrap_or(Tone::Neutral), cx);
    Some(
        div()
            .self_start()
            .max_w_full()
            .px_2()
            .py(px(2.))
            .rounded_full()
            .meta()
            .bg(bg)
            .text_color(fg)
            .child(label.to_string()),
    )
}

pub fn render(
    ws: &Workspace,
    shown: &str,
    at: usize,
    data: &Panel,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let theme = cx.theme();
    let (muted, surface, border, accent, green) = (
        theme.muted_foreground,
        theme.muted,
        theme.border,
        theme.primary,
        theme.success,
    );
    let kind = data.layout();
    let cards = matches!(kind, Layout::Cards | Layout::Gallery);
    let checks = kind == Layout::Checklist;
    let items = data.items();
    let key = |index: usize| (shown.to_owned(), at, index, items[index].name.to_string());
    let checked = |idx: usize| items[idx].done.unwrap_or(false) ^ ws.checklist.contains(&key(idx));

    let done = if checks {
        (0..items.len()).filter(|&idx| checked(idx)).count()
    } else {
        0
    };
    let mut panel = div()
        .flex()
        .flex_col()
        .gap_3()
        .min_w_0()
        .line_height(relative(1.45))
        .when(!cards, |d| {
            d.p_4()
                .border_1()
                .border_color(border)
                .rounded(px(radius::L))
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .text_size(rems(1.05))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(data.title().to_owned()),
                )
                .child(div().meta().text_color(muted).child(if checks {
                    format!("{done} / {}", items.len())
                } else {
                    "from the agent".to_string()
                })),
        )
        .children(
            data.caption()
                .map(|t| div().small().text_color(muted).child(t.to_owned())),
        );
    if checks {
        panel = panel.child(meter(done as f32 / items.len() as f32, green, cx));
    }
    let blue = marks::colors(Tone::Info, cx).0;
    let colors = [blue, green, accent, theme.danger, theme.warning];
    if matches!(kind, Layout::Line | Layout::Donut | Layout::Bars) {
        if let Some((a, b, _)) = data.comparison() {
            panel = panel.child(div().flex().flex_wrap().gap_3().children(
                [a, b].into_iter().enumerate().map(|(i, name)| {
                    div()
                        .small()
                        .text_color(colors[i])
                        .child(format!("●  {name}"))
                }),
            ));
        }
        let chart = plot(data, colors, border);
        panel = if kind == Layout::Donut {
            panel.child(chart)
        } else {
            let scale = data.scale();
            let axis = div()
                .flex()
                .flex_col()
                .justify_between()
                .items_end()
                .flex_none()
                .h(px(182.))
                .meta()
                .text_color(muted)
                .font_features(tabular())
                .child(scale.to_string())
                .child(if scale.is_multiple_of(2) {
                    (scale / 2).to_string()
                } else {
                    format!("{}.5", scale / 2)
                })
                .child("0");
            panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(axis)
                    .child(div().min_w_0().flex_1().child(chart)),
            )
        };
    }
    let columns = if cards && ws.reading_width >= 480. && items.len() > 1 {
        2
    } else {
        1
    };
    let mut rows = div().grid().grid_cols(columns).gap_3();
    for (idx, item) in items.iter().enumerate() {
        let mut row = div().min_w_0().flex().flex_col().gap_2();
        if cards {
            row = row
                .when(kind == Layout::Cards, |d| {
                    d.p_3()
                        .border_1()
                        .border_color(border)
                        .rounded(px(radius::L))
                })
                .children(picture(
                    item,
                    true,
                    surface,
                    SharedString::from(format!("panel-image-{shown}-{at}-{idx}")),
                    cx,
                ));
        }
        let title = if matches!(kind, Layout::Ranking | Layout::Line | Layout::Bars) {
            format!("{}.  {}", idx + 1, item.name)
        } else {
            item.name.to_string()
        };
        let mut head = div().flex().items_center().gap_2().min_w_0();
        if checks {
            let yes = checked(idx);
            head = head.child(
                div()
                    .flex_none()
                    .size(px(18.))
                    .rounded_full()
                    .border_1()
                    .border_color(if yes { green } else { muted })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(green)
                    .small()
                    .child(if yes { "✓" } else { "" }),
            );
        }
        if kind == Layout::Donut {
            head = head.child(
                div()
                    .size(px(9.))
                    .rounded_full()
                    .bg(colors[idx % colors.len()]),
            );
        }
        head = head
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .body()
                    .font_weight(FontWeight::MEDIUM)
                    .when(checks && checked(idx), |d| d.text_color(muted))
                    .child(title),
            )
            .children(item.value.map(|v| {
                div()
                    .small()
                    .font_features(tabular())
                    .when(data.comparison().is_some(), |d| d.text_color(blue))
                    .child(data.label(v))
            }))
            .children(data.comparison().map(|(_, _, values)| {
                div()
                    .small()
                    .font_features(tabular())
                    .text_color(green)
                    .child(data.label(values[idx]))
            }));
        if kind == Layout::Specs && ws.reading_width > 400. {
            head = head.children(badge(item, cx));
        }
        row = row.child(head);
        if kind != Layout::Specs || ws.reading_width <= 400. {
            row = row.children(badge(item, cx));
        }
        if kind == Layout::Ranking {
            row = row.child(meter(
                item.value.unwrap_or(0) as f32 / data.scale() as f32,
                accent,
                cx,
            ));
        }
        row = row.children(
            item.detail
                .as_ref()
                .map(|s| div().small().text_color(muted).child(s.to_string())),
        );
        if checks {
            let k = key(idx);
            rows = rows.child(
                row.id(SharedString::from(format!("check-{shown}-{at}-{idx}")))
                    .cursor_pointer()
                    .rounded(px(radius::M))
                    .hover(|d| d.bg(surface))
                    .on_press(
                        "chat.checklist",
                        cx.listener(move |ws, _, _, cx| {
                            if !ws.checklist.remove(&k) {
                                ws.checklist.insert(k.clone());
                            }
                            cx.notify();
                        }),
                    ),
            );
        } else if kind == Layout::Ranking && item.image.is_some() {
            rows = rows.child(
                div()
                    .flex()
                    .gap_3()
                    .children(picture(
                        item,
                        false,
                        surface,
                        SharedString::from(format!("panel-image-{shown}-{at}-{idx}")),
                        cx,
                    ))
                    .child(row.flex_1()),
            );
        } else {
            rows = rows.child(row.when(idx > 0 && kind == Layout::Specs, |d| {
                d.pt_3().border_t_1().border_color(border)
            }));
        }
    }
    panel = panel.child(rows);
    if checks
        && ws
            .checklist
            .iter()
            .any(|(chat, block, _, _)| chat == shown && *block == at)
    {
        let chat = shown.to_owned();
        panel = panel.child(
            div()
                .id(SharedString::from(format!("reset-{shown}-{at}")))
                .small()
                .cursor_pointer()
                .text_color(muted)
                .hover(|d| d.text_color(accent))
                .child(crate::i18n::UI_RESET_CHECKLIST.get())
                .on_press(
                    "chat.reset_checklist",
                    cx.listener(move |ws, _, _, cx| {
                        ws.checklist
                            .retain(|(id, block, _, _)| id != &chat || *block != at);
                        cx.notify();
                    }),
                ),
        );
    }
    panel.into_any_element()
}

fn plot(panel: &Panel, colors: [Hsla; 5], border: Hsla) -> impl IntoElement {
    let kind = panel.layout();
    let values: Vec<_> = panel
        .items()
        .iter()
        .map(|i| i.value.unwrap_or_default() as f32)
        .collect();
    let comparison = panel
        .comparison()
        .map(|(_, _, v)| v.iter().map(|n| *n as f32).collect::<Vec<_>>());
    let scale = panel.scale() as f32;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height) - 8.;
            let pos = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y + 4.));
            if kind == Layout::Donut {
                let total = values.iter().sum::<f32>();
                let r = w.min(h) * 0.38;
                let mut start = -FRAC_PI_2;
                for (idx, value) in values.iter().enumerate() {
                    let angle = TAU * value / total;
                    if angle > 0. {
                        let steps = (angle * 24.).ceil() as usize;
                        super::glyph::paint_line(
                            (0..=steps).map(|step| {
                                let a = start + angle * step as f32 / steps as f32;
                                pos(w * 0.5 + r * a.cos(), h * 0.5 + r * a.sin())
                            }),
                            r * 0.48,
                            colors[idx % colors.len()],
                            window,
                        );
                    }
                    start += angle;
                }
            } else {
                for i in 0..=4 {
                    let y = h * i as f32 / 4.;
                    super::glyph::paint_line(
                        [pos(0., y), pos(w, y)].into_iter(),
                        1.,
                        border,
                        window,
                    );
                }
                let step = w / values.len() as f32;
                let width = if comparison.is_some() {
                    (step * 0.30).min(48.)
                } else {
                    (step * 0.62).min(76.)
                };
                for (idx, series) in std::iter::once(&values)
                    .chain(comparison.iter())
                    .enumerate()
                {
                    let offset = if comparison.is_some() && kind == Layout::Bars {
                        (idx as f32 - 0.5) * width * 1.12
                    } else {
                        0.
                    };
                    let points = series
                        .iter()
                        .enumerate()
                        .map(|(i, v)| pos(step * (i as f32 + 0.5) + offset, h * (1. - v / scale)));
                    if kind == Layout::Line {
                        super::glyph::paint_line(points.clone(), 2., colors[idx], window);
                    }
                    for p in points {
                        let (width, height) = if kind == Layout::Bars {
                            (width, f32::from(pos(0., h).y - p.y))
                        } else {
                            (8., 8.)
                        };
                        let y = if kind == Layout::Bars {
                            p.y
                        } else {
                            p.y - px(4.)
                        };
                        if height > 0. {
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(p.x - px(width / 2.), y),
                                        size(px(width), px(height)),
                                    ),
                                    colors[idx],
                                )
                                .corner_radii(px(4.)),
                            );
                        }
                    }
                }
            }
        },
    )
    .w_full()
    .h(px(172.))
}
