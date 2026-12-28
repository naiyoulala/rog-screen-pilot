use crate::{
    control::{Change, Reply, Request},
    monitor::{Detection, Setting},
    shell,
};
use gpui::{prelude::*, *};
use std::{borrow::Cow, sync::mpsc::Sender, time::Instant};

pub const WIDTH: i32 = 328;
pub const HEIGHT: i32 = 210;
const ACCENT: u32 = 0xff3858;
const WHITE: u32 = 0xf6f6fb;
const MUTED: u32 = 0x9295a2;

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "pilot" => include_bytes!("../assets/pilot.svg"),
            "sun" => include_bytes!("../assets/sun.svg"),
            "contrast" => include_bytes!("../assets/contrast.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

pub struct Panel {
    tx: Sender<Request>,
    values: [Option<u32>; 2],
    revision: u64,
    latest: [u64; 2],
    dragging: Option<Setting>,
    loading: bool,
    error: Option<Detection>,
    rejected: [bool; 2],
    lost_focus: Option<Instant>,
}

fn percent_at(x: Pixels, bounds: Bounds<Pixels>) -> u32 {
    let relative = (x - bounds.origin.x - px(9.)) / (bounds.size.width - px(18.));
    (relative.clamp(0., 1.) * 100.).round() as u32
}

impl Panel {
    pub fn new(tx: Sender<Request>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && shell::visible(window) {
                this.lost_focus = Some(Instant::now());
                this.close(window, cx);
            }
        })
        .detach();
        window.on_window_should_close(cx, |window, _| {
            shell::hide(window);
            false
        });
        Self {
            tx,
            values: [None; 2],
            revision: 0,
            latest: [0; 2],
            dragging: None,
            loading: true,
            error: None,
            rejected: [false; 2],
            lost_focus: None,
        }
    }

    fn close(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.finish(cx);
        shell::hide(window);
    }

    pub fn toggle(&mut self, at: Option<(i32, i32)>, window: &mut Window, cx: &mut Context<Self>) {
        // Clicking the notification area can deactivate the popup before button-up.
        if at.is_some() {
            if shell::visible(window) {
                self.close(window, cx);
                return;
            }
            if self
                .lost_focus
                .take()
                .is_some_and(|t| t.elapsed().as_millis() < 220)
            {
                return;
            }
        }
        self.finish(cx);
        self.values = [None; 2];
        self.error = None;
        self.rejected = [false; 2];
        self.loading = true;
        self.revision += 1;
        self.latest = [self.revision; 2];
        let _ = self.tx.send(Request::Refresh(self.revision));
        shell::show(window, at);
        cx.notify();
    }

    pub fn receive(&mut self, reply: Reply, cx: &mut Context<Self>) {
        match reply {
            Reply::Snapshot(id, result) if id == self.revision => {
                self.loading = false;
                match result {
                    Ok(levels) => self.values = levels.map(|v| v.map(|l| l.percent())),
                    Err(err) => self.error = Some(err),
                }
            }
            Reply::Confirmed(change, level, matched) => {
                let i = change.setting as usize;
                if self.latest[i] != change.revision {
                    return;
                }
                self.values[i] = level.map(|l| l.percent());
                self.rejected[i] = !matched;
                if level.is_none() && self.dragging == Some(change.setting) {
                    self.dragging = None;
                }
            }
            _ => return,
        }
        cx.notify();
    }

    fn adjust(&mut self, setting: Setting, value: u32, cx: &mut Context<Self>) {
        let i = setting as usize;
        if self.values[i].is_none() || self.values[i] == Some(value) {
            return;
        }
        self.values[i] = Some(value);
        self.revision += 1;
        self.latest[i] = self.revision;
        self.rejected[i] = false;
        let _ = self.tx.send(Request::Adjust(Change {
            setting,
            percent: value,
            revision: self.revision,
        }));
        cx.notify();
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        if self.dragging.take().is_some() {
            let _ = self.tx.send(Request::Finish);
            cx.notify();
        }
    }

    fn status(&self) -> (&'static str, u32) {
        const WARN: u32 = 0xffb556;
        if self.loading {
            return ("读取中", MUTED);
        }
        match self.error {
            Some(Detection::Missing) => ("未连接", MUTED),
            Some(Detection::Ambiguous) => ("无法区分设备", WARN),
            Some(Detection::Unavailable) => ("设备不可用", WARN),
            None if self.values == [None; 2] => ("请检查 DDC/CI", WARN),
            None if self.values.contains(&None) => ("部分不可用", WARN),
            None if self.rejected.contains(&true) => ("设置未生效", WARN),
            None => ("已连接", 0x5de2b0),
        }
    }

    fn slider(&self, setting: Setting, cx: &Context<Self>) -> impl IntoElement {
        let (icon, label) = match setting {
            Setting::Brightness => ("sun", "亮度"),
            Setting::Contrast => ("contrast", "对比度"),
        };
        let value = self.values[setting as usize];
        let active = self.dragging == Some(setting);
        let enabled = value.is_some();
        let entity = cx.entity();
        let track = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let start = bounds.origin.x + px(9.);
                let len = bounds.size.width - px(18.);
                let filled = len * (value.unwrap_or_default() as f32 / 100.);
                let y = bounds.center().y;
                let bar = |width| Bounds::new(point(start, y - px(2.5)), size(width, px(5.)));
                window.paint_quad(fill(bar(len), rgb(0x383a46)).corner_radii(px(2.5)));
                if !enabled {
                    return;
                }
                if filled > px(0.) {
                    window.paint_quad(fill(bar(filled), rgb(ACCENT)).corner_radii(px(2.5)));
                }
                let circle = |r: f32| {
                    Bounds::new(
                        point(start + filled - px(r), y - px(r)),
                        size(px(2. * r), px(2. * r)),
                    )
                };
                if active {
                    window.paint_quad(fill(circle(13.), rgba(0xff385841)).corner_radii(px(13.)));
                }
                window.paint_quad(fill(circle(8.), rgb(WHITE)).corner_radii(px(8.)));
                window.paint_quad(
                    fill(circle(if active { 4.5 } else { 3.5 }), rgb(ACCENT)).corner_radii(px(5.)),
                );

                let down = entity.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && bounds.contains(&e.position)
                    {
                        down.update(cx, |this, cx| {
                            this.dragging = Some(setting);
                            this.adjust(setting, percent_at(e.position.x, bounds), cx);
                            cx.notify();
                        });
                    }
                });
                let moving = entity.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble && moving.read(cx).dragging == Some(setting) {
                        moving.update(cx, |this, cx| {
                            if e.pressed_button == Some(MouseButton::Left) {
                                this.adjust(setting, percent_at(e.position.x, bounds), cx);
                            } else {
                                this.finish(cx);
                            }
                        });
                    }
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && entity.read(cx).dragging == Some(setting)
                    {
                        entity.update(cx, |this, cx| {
                            this.adjust(setting, percent_at(e.position.x, bounds), cx);
                            this.finish(cx);
                        });
                    }
                });
            },
        )
        .size_full();

        div()
            .flex()
            .flex_col()
            .w_full()
            .h(px(58.))
            .when(!enabled, |s| s.opacity(0.52))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(26.))
                    .child(
                        div()
                            .flex()
                            .gap(px(9.))
                            .items_center()
                            .child(svg().path(icon).size(px(18.)).text_color(rgb(0xd9dbe4)))
                            .child(label),
                    )
                    .child(
                        div()
                            .font_family("Segoe UI")
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .text_color(rgb(if active { ACCENT } else { WHITE }))
                            .child(value.map(|v| v.to_string()).unwrap_or_else(|| "—".into())),
                    ),
            )
            .child(
                div()
                    .h(px(32.))
                    .mx(px(-7.))
                    .when(enabled, |s| s.cursor_pointer())
                    .child(track),
            )
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (status, color) = self.status();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x17181f))
            .text_color(rgb(WHITE))
            .font_family("Microsoft YaHei UI")
            .text_size(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(20.))
                    .h(px(53.))
                    .bg(rgb(0x1e1f28))
                    .border_b_1()
                    .border_color(rgb(0x30313c))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .font_family("Segoe UI")
                            .child(
                                svg()
                                    .path("pilot")
                                    .w(px(25.))
                                    .h(px(22.))
                                    .text_color(rgb(ACCENT)),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(15.))
                                    .child("ROG"),
                            )
                            .child(
                                div()
                                    .text_color(rgb(0xb6bac8))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("XG27UCS"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_color(rgb(0xb6bac8))
                            .text_size(px(12.))
                            .child(div().size(px(6.)).rounded_full().bg(rgb(color)))
                            .child(status),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(22.))
                    .pt(px(14.))
                    .gap(px(10.))
                    .child(self.slider(Setting::Brightness, cx))
                    .child(self.slider(Setting::Contrast, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::percent_at;
    use gpui::{Bounds, point, px, size};
    #[test]
    fn drag_clamps_beyond_track() {
        let b = Bounds::new(point(px(10.), px(0.)), size(px(218.), px(32.)));
        assert_eq!(
            [-50., 19., 79., 119., 179., 219., 400.].map(|x| percent_at(px(x), b)),
            [0, 0, 30, 50, 80, 100, 100]
        );
    }
}
