//! GPUI 界面：Argus 风格浅色主题 + 心跳图（sparkline）+ 自绘标题栏。

use std::time::{Duration, Instant};

use gpui::{
    canvas, div, hsla, img, point, prelude::*, px, rgb, rgba, svg, BoxShadow, Context, Div,
    FontWeight, PathBuilder, Render, Window, WindowControlArea,
};

use crate::model::{self, fmt_bytes, fmt_mb, Area, RunResult, Settings};
use crate::winmem::{self, MemStats};

// 浅色主题
const BG: u32 = 0xf1f3f7;
const CARD: u32 = 0xffffff;
const SOFT: u32 = 0xf7f9fc;
const BORDER: u32 = 0xe2e6ee;
const TEXT: u32 = 0x14171c;
const MUTED: u32 = 0x6b7280;
const ACCENT: u32 = 0x2f6fed;
const GREEN: u32 = 0x16a34a;
const AMBER: u32 = 0xd97706;
const PURPLE: u32 = 0x7c3aed;

/// 心跳图历史长度
const HIST: usize = 56;

pub struct MemApp {
    stats: MemStats,
    settings: Settings,
    logs: Vec<String>,
    running: bool,
    admin: bool,
    armed: bool,
    last_auto: Option<Instant>,
    last_skip: Option<Instant>,
    last_run: Option<Instant>,
    last_freed: i64,
    total_freed: i64,
    self_ws: u64,
    topmost: bool,
    rx: Option<std::sync::mpsc::Receiver<Msg>>,
    hist_load: Vec<f32>,
    hist_avail: Vec<f32>,
    hist_cache: Vec<f32>,
    hist_commit: Vec<f32>,
    last_sample: Option<Instant>,
}

enum Msg {
    Line(String),
    Done(RunResult),
}

impl MemApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let topmost = settings.topmost;
        let mut app = Self {
            stats: winmem::stats(),
            settings,
            logs: Vec::new(),
            running: false,
            admin: winmem::is_admin(),
            armed: false,
            last_auto: None,
            last_skip: None,
            last_run: None,
            last_freed: 0,
            total_freed: 0,
            self_ws: winmem::self_working_set(),
            topmost,
            rx: None,
            hist_load: Vec::new(),
            hist_avail: Vec::new(),
            hist_cache: Vec::new(),
            hist_commit: Vec::new(),
            last_sample: None,
        };

        // 启动时先落盘一次，保证配置文件包含全部键
        app.settings.save();

        // 同步给窗口关闭拦截与托盘
        winmem::set_close_to_tray(app.settings.close_to_tray);
        app.sample();

        app.push_log(if app.admin {
            "已获得管理员权限，可整理全部内存区域".into()
        } else {
            "当前为标准权限，部分区域会失败（建议以管理员身份运行）".into()
        });

        // 恢复上次的置顶状态（窗口此时还没创建，延迟应用）
        if topmost {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(1500));
                winmem::set_always_on_top(true);
            });
        }

        // 界面时钟：1 秒驱动，实际采样频率由设置决定
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(1))
                    .await;
                if weak
                    .update(cx, |this, cx| {
                        this.tick(cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        app
    }

    fn push_log(&mut self, line: String) {
        self.logs.insert(0, line);
        if self.logs.len() > 60 {
            self.logs.truncate(60);
        }
    }

    fn sample(&mut self) {
        let s = self.stats;
        let total = s.total.max(1) as f32;
        self.hist_load.push(s.load as f32 / 100.0);
        self.hist_avail.push((s.avail as f32 / total).clamp(0.0, 1.0));
        self.hist_cache.push((s.cache as f32 / total).clamp(0.0, 1.0));
        self.hist_commit
            .push((s.commit as f32 / s.commit_limit.max(1) as f32).clamp(0.0, 1.0));
        for h in [
            &mut self.hist_load,
            &mut self.hist_avail,
            &mut self.hist_cache,
            &mut self.hist_commit,
        ] {
            if h.len() > HIST {
                h.remove(0);
            }
        }
        self.last_sample = Some(Instant::now());
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        // 托盘命令
        match winmem::take_tray_command() {
            1 => {
                winmem::show_main_window();
                // 窗口隐藏期间 GPUI 不会主动绘制，恢复后强制重绘一帧
                cx.notify();
            }
            2 => self.start_optimize(cx, "托盘"),
            3 => {
                winmem::remove_tray();
                cx.quit();
                return;
            }
            _ => {}
        }

        self.drain_progress();

        let due = self
            .last_sample
            .map(|t| t.elapsed() >= Duration::from_secs(self.settings.refresh_secs))
            .unwrap_or(true);
        if due {
            self.stats = winmem::stats();
            self.self_ws = winmem::self_working_set();
            self.sample();
            self.maybe_auto(cx);
        }

        cx.notify();
    }

    fn drain_progress(&mut self) {
        let Some(rx) = self.rx.take() else {
            return;
        };
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(Msg::Line(line)) => self.push_log(line),
                Ok(Msg::Done(result)) => {
                    self.apply_result(result);
                    done = true;
                    break;
                }
                Err(_) => break,
            }
        }
        if !done {
            self.rx = Some(rx);
        }
    }

    fn maybe_auto(&mut self, cx: &mut Context<Self>) {
        if !self.settings.auto_enabled || self.running {
            return;
        }
        let free = self.stats.free_pct();
        if self.armed {
            if free >= self.settings.stop_above as f64 {
                self.armed = false;
                self.push_log(format!("空闲内存回到 {free:.0}%，自动整理解除待命"));
            }
            return;
        }
        if free >= self.settings.start_below as f64 {
            return;
        }
        if let Some(t) = self.last_auto {
            if t.elapsed().as_secs() < self.settings.interval_secs {
                return;
            }
        }
        if self.settings.skip_fullscreen && winmem::foreground_is_fullscreen() {
            let should_log = self
                .last_skip
                .map(|t| t.elapsed() > Duration::from_secs(60))
                .unwrap_or(true);
            if should_log {
                self.last_skip = Some(Instant::now());
                self.push_log("自动整理跳过：检测到全屏程序".into());
            }
            return;
        }
        self.armed = true;
        self.last_auto = Some(Instant::now());
        self.start_optimize(cx, "自动");
    }

    fn start_optimize(&mut self, cx: &mut Context<Self>, reason: &'static str) {
        if self.running {
            return;
        }
        let areas = self.settings.selected_areas();
        if areas.is_empty() {
            self.push_log("没有勾选任何内存区域".into());
            cx.notify();
            return;
        }
        let clear_clipboard = self.settings.clear_clipboard;
        self.running = true;
        self.push_log(format!("{reason}整理开始 · {} 个区域", areas.len()));
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<Msg>();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = model::run(&areas, clear_clipboard, |line| {
                let _ = tx.send(Msg::Line(line));
            });
            let _ = tx.send(Msg::Done(result));
        });
    }

    fn apply_result(&mut self, result: RunResult) {
        self.running = false;
        self.stats = result.after;
        self.last_freed = result.freed_bytes;
        if result.freed_bytes > 0 {
            self.total_freed += result.freed_bytes;
        }
        self.last_run = Some(Instant::now());
        self.sample();
        self.push_log(format!("整理完成 · 可用内存 {}", fmt_mb(result.freed_bytes)));
    }
}

// ---------- 小部件 ----------

fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_lg()
        .p_4()
        .gap_3()
}

fn dot(color: u32) -> Div {
    div().size(px(6.0)).rounded_full().bg(rgb(color))
}

/// Fritsch–Carlson 单调三次切线（Argus charts/geometry.rs 的 through() 同款思路）
fn monotone_tangents(ys: &[f32], dx: f32) -> Vec<f32> {
    let n = ys.len();
    let mut d = Vec::with_capacity(n.saturating_sub(1));
    for i in 0..n - 1 {
        d.push((ys[i + 1] - ys[i]) / dx);
    }
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 {
            0.0
        } else {
            (d[i - 1] + d[i]) / 2.0
        };
    }
    for i in 0..n - 1 {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
            continue;
        }
        let a = m[i] / d[i];
        let b = m[i + 1] / d[i];
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            m[i] = t * a * d[i];
            m[i + 1] = t * b * d[i];
        }
    }
    m
}

/// 心跳图：单调三次平滑曲线 + 曲线下面积填充（参考 Argus 的 vitals 曲线）
fn sparkline(series: Vec<f32>, color: u32) -> impl IntoElement {
    canvas(
        move |bounds, _window, _cx| (bounds, series),
        move |_bounds, (bounds, series), window, _cx| {
            if series.len() < 2 {
                return;
            }
            let wf: f32 = bounds.size.width.into();
            let hf: f32 = bounds.size.height.into();
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let n = series.len();

            // 自动缩放：数据平稳时也能看出起伏
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for v in &series {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
            let span = (hi - lo).max(0.0001);
            let pad = hf * 0.14;

            let ys: Vec<f32> = series
                .iter()
                .map(|v| {
                    let norm = (*v - lo) / span;
                    oy + hf - pad - (hf - pad * 2.0) * norm
                })
                .collect();
            let dx = wf / (n - 1) as f32;
            let tangents = monotone_tangents(&ys, dx);
            let x_at = |i: usize| ox + dx * i as f32;

            // 面积填充（低透明度）
            let mut area = PathBuilder::fill();
            area.move_to(point(px(x_at(0)), px(ys[0])));
            for i in 0..n - 1 {
                let c1 = point(px(x_at(i) + dx / 3.0), px(ys[i] + tangents[i] * dx / 3.0));
                let c2 = point(
                    px(x_at(i + 1) - dx / 3.0),
                    px(ys[i + 1] - tangents[i + 1] * dx / 3.0),
                );
                area.cubic_bezier_to(point(px(x_at(i + 1)), px(ys[i + 1])), c1, c2);
            }
            area.line_to(point(px(x_at(n - 1)), px(oy + hf)));
            area.line_to(point(px(x_at(0)), px(oy + hf)));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(path, rgba(((color as u32) << 8) | 0x24));
            }

            // 曲线
            let mut line = PathBuilder::stroke(px(1.6));
            line.move_to(point(px(x_at(0)), px(ys[0])));
            for i in 0..n - 1 {
                let c1 = point(px(x_at(i) + dx / 3.0), px(ys[i] + tangents[i] * dx / 3.0));
                let c2 = point(
                    px(x_at(i + 1) - dx / 3.0),
                    px(ys[i + 1] - tangents[i + 1] * dx / 3.0),
                );
                line.cubic_bezier_to(point(px(x_at(i + 1)), px(ys[i + 1])), c1, c2);
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .h(px(42.0))
    .w_full()
}

fn metric_card(
    title: &'static str,
    title_color: u32,
    value: String,
    unit: String,
    sub: String,
    series: Vec<f32>,
    line_color: u32,
) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_lg()
        .p_3()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(dot(title_color))
                        .child(div().text_xs().text_color(rgb(MUTED)).child(title)),
                )
                .child(div().text_xs().text_color(rgb(MUTED)).child(sub)),
        )
        .child(
            div()
                .flex()
                .items_end()
                .gap_1()
                .child(
                    div()
                        .text_2xl()
                        .text_color(rgb(TEXT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
                .child(div().text_xs().text_color(rgb(MUTED)).child(unit)),
        )
        .child(sparkline(series, line_color))
}

fn switch(on: bool) -> Div {
    div()
        .flex()
        .items_center()
        .px_2()
        .py_1()
        .rounded_full()
        .bg(if on { rgb(0xdcfce7) } else { rgb(0xeef1f6) })
        .child(
            div()
                .text_xs()
                .text_color(if on { rgb(GREEN) } else { rgb(MUTED) })
                .child(if on { "已开启" } else { "已关闭" }),
        )
}

fn step_button(id: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(20.0))
        .rounded_sm()
        .bg(rgb(SOFT))
        .border_1()
        .border_color(rgb(BORDER))
        .text_xs()
        .text_color(rgb(TEXT))
        .child(label)
}

fn win_button(id: &'static str, label: &'static str, danger: bool, active: bool) -> gpui::Stateful<Div> {
    let base = if active { rgb(0xdbeafe) } else { rgb(CARD) };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(34.0))
        .h(px(26.0))
        .rounded_sm()
        .bg(base)
        .text_sm()
        .text_color(if active {
            rgb(ACCENT)
        } else if danger {
            rgb(MUTED)
        } else {
            rgb(TEXT)
        })
        // 悬浮阴影（与图标按钮保持一致）
        .hover(|mut style| {
            style.box_shadow = Some(vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.18),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
                inset: false,
            }]);
            style
        })
        .child(label)
}

fn win_icon_button(id: &'static str, icon: &'static str, active: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(34.0))
        .h(px(26.0))
        .rounded_sm()
        .bg(if active { rgb(0xdbeafe) } else { rgb(CARD) })
        // 悬浮阴影
        .hover(|mut style| {
            style.box_shadow = Some(vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.18),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
                inset: false,
            }]);
            style
        })
        .child(
            // GPUI 的 Svg 只在设置了 text_color 时才绘制（颜色会替换图标填色）
            svg()
                .path(icon)
                .size(px(14.0))
                .text_color(if active { rgb(ACCENT) } else { rgb(MUTED) }),
        )
}

fn win_close_button() -> gpui::Stateful<Div> {
    div()
        .id("btn-close")
        .flex()
        .items_center()
        .justify_center()
        .w(px(34.0))
        .h(px(26.0))
        .rounded_sm()
        .text_sm()
        .text_color(rgb(MUTED))
        // 悬浮红色背景
        .hover(|style| style.bg(rgb(0xdc2626)).text_color(rgb(0xffffff)))
        .child("✕")
}

fn area_row(area: Area, on: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(if on { rgb(0xf3f7ff) } else { rgb(SOFT) })
        .border_1()
        .border_color(if on { rgb(0xc7dbff) } else { rgb(BORDER) })
        .child(
            div()
                .size(px(10.0))
                .rounded_sm()
                .bg(if on { rgb(ACCENT) } else { rgb(0xd5dbe6) }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_1()
                .child(div().text_sm().text_color(rgb(TEXT)).child(area.label()))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(format!("· {}", area.desc())),
                ),
        )
}

// ---------- 渲染 ----------

impl Render for MemApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stats = self.stats;
        let settings = &self.settings;
        let admin = self.admin;
        let running = self.running;
        let armed = self.armed;
        let topmost = self.topmost;
        let maximized = window.is_maximized();

        // ---- 标题栏 ----
        let titlebar = div()
            .flex()
            .items_center()
            .h(px(40.0))
            .px_3()
            .gap_2()
            .bg(rgb(CARD))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                // 标题栏图标：与任务栏/exe 同一个图标
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(img("icons/app.png").size(px(22.0)).rounded_md()),
            )
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("MemCleaner"),
                    ),
            )
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child("内存整理"),
                    ),
            )
            // 拖动区：Windows 上由 WM_NCHITTEST 返回 HTCAPTION 走系统原生拖动
            .child(
                div()
                    .id("titlebar-drag")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            // 置顶（GPUI svg 图标）
            .child(
                win_icon_button(
                    "btn-pin",
                    if topmost {
                        "icons/pin-active.svg"
                    } else {
                        "icons/pin.svg"
                    },
                    topmost,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.topmost = !this.topmost;
                    winmem::set_always_on_top(this.topmost);
                    this.settings.topmost = this.topmost;
                    this.settings.save();
                    this.push_log(if this.topmost {
                        "窗口已置顶".into()
                    } else {
                        "已取消置顶".into()
                    });
                    cx.notify();
                })),
            )
            // 最小化
            .child(win_button("btn-min", "—", false, false).on_click(cx.listener(
                |_, _, window, _| {
                    window.minimize_window();
                },
            )))
            // 最大化 / 还原：未最大化显示单个方块，最大化后显示两个方块
            .child(
                win_icon_button(
                    "btn-max",
                    if maximized {
                        "icons/restore.svg"
                    } else {
                        "icons/maximize.svg"
                    },
                    false,
                )
                .on_click(cx.listener(|_, _, _, cx| {
                    winmem::toggle_maximize();
                    // ShowWindowAsync 是异步的，稍后再刷新一次图标状态
                    cx.spawn(async move |weak, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(350))
                            .await;
                        let _ = weak.update(cx, |_, cx| cx.notify());
                    })
                    .detach();
                })),
            )
            // 关闭（按设置：隐藏托盘 / 退出）
            .child(win_close_button().on_click(cx.listener(|this, _, _, cx| {
                if this.settings.close_to_tray {
                    winmem::hide_main_window();
                    this.push_log("已隐藏到托盘（托盘图标可恢复）".into());
                    cx.notify();
                } else {
                    winmem::remove_tray();
                    cx.quit();
                }
            })));

        // ---- 四个心跳图卡片 ----
        let metrics = div()
            .flex()
            .gap_3()
            .child(metric_card(
                "物理内存使用率",
                ACCENT,
                format!("{}", stats.load),
                "%".into(),
                format!("{} / {}", fmt_bytes(stats.avail), fmt_bytes(stats.total)),
                self.hist_load.clone(),
                ACCENT,
            ))
            .child(metric_card(
                "可用内存",
                GREEN,
                fmt_bytes(stats.avail),
                String::new(),
                format!("空闲 {:.0}%", stats.free_pct()),
                self.hist_avail.clone(),
                GREEN,
            ))
            .child(metric_card(
                "系统文件缓存",
                AMBER,
                fmt_bytes(stats.cache),
                String::new(),
                "备用/缓存页".into(),
                self.hist_cache.clone(),
                AMBER,
            ))
            .child(metric_card(
                "提交内存",
                PURPLE,
                fmt_bytes(stats.commit),
                String::new(),
                format!("上限 {}", fmt_bytes(stats.commit_limit)),
                self.hist_commit.clone(),
                PURPLE,
            ));

        // ---- 内存区域 ----
        let mut area_list = div().flex().flex_col().gap_2();
        for area in Area::ALL {
            let on = settings.area(area);
            area_list = area_list.child(area_row(area, on).id(("area", area.index())).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.settings.toggle(area);
                    this.settings.save();
                    cx.notify();
                }),
            ));
        }

        let selected = settings.selected_count();
        let optimize_button = div()
            .id("optimize")
            .flex()
            .items_center()
            .justify_center()
            .h(px(40.0))
            .w_full()
            .rounded_md()
            .bg(if running { rgb(0xc9d6ea) } else { rgb(ACCENT) })
            .text_color(rgb(0xffffff))
            .font_weight(FontWeight::SEMIBOLD)
            .child(if running {
                "整理中…".to_string()
            } else {
                format!("立即整理（{selected} 个区域）")
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.start_optimize(cx, "手动");
            }));

        let areas_card = card()
            .flex_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("内存区域"),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child("点击切换")),
            )
            .child(area_list)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(optimize_button)
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(if self.last_run.is_none() {
                                "尚未整理".to_string()
                            } else {
                                format!("上次释放 {}", fmt_mb(self.last_freed))
                            }),
                    ),
            );

        // ---- 右侧：自动整理 + 行为设置 ----
        let auto_card = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("自动整理"),
                    )
                    .child(
                        div()
                            .id("auto-toggle")
                            .child(switch(settings.auto_enabled))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.auto_enabled = !this.settings.auto_enabled;
                                if !this.settings.auto_enabled {
                                    this.armed = false;
                                }
                                this.settings.save();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("双阈值：低于下限开始，高于上限解除"),
            )
            .child({
                let v = settings.start_below;
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(TEXT)).child("空闲低于"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(step_button("start-dec", "−").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.settings.start_below =
                                        this.settings.start_below.saturating_sub(5).max(5);
                                    if this.settings.stop_above <= this.settings.start_below {
                                        this.settings.stop_above = this.settings.start_below + 5;
                                    }
                                    this.settings.save();
                                    cx.notify();
                                },
                            )))
                            .child(
                                div().flex().items_center().justify_center().text_sm().text_color(rgb(TEXT)).w(px(44.0))
                                    .child(format!("{v}%")),
                            )
                            .child(step_button("start-inc", "+").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.settings.start_below = (this.settings.start_below + 5)
                                        .min(this.settings.stop_above - 5);
                                    this.settings.save();
                                    cx.notify();
                                },
                            ))),
                    )
            })
            .child({
                let v = settings.stop_above;
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(TEXT)).child("空闲高于"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(step_button("stop-dec", "−").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.settings.stop_above = (this.settings.stop_above - 5)
                                        .max(this.settings.start_below + 5);
                                    this.settings.save();
                                    cx.notify();
                                },
                            )))
                            .child(
                                div().flex().items_center().justify_center().text_sm().text_color(rgb(TEXT)).w(px(44.0))
                                    .child(format!("{v}%")),
                            )
                            .child(step_button("stop-inc", "+").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.settings.stop_above = (this.settings.stop_above + 5).min(95);
                                    this.settings.save();
                                    cx.notify();
                                },
                            ))),
                    )
            })
            .child({
                let v = settings.interval_secs;
                let label = if v >= 60 {
                    format!("{} 分钟", v / 60)
                } else {
                    format!("{v} 秒")
                };
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(TEXT)).child("最小间隔"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(step_button("int-dec", "−").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.settings.interval_secs =
                                        this.settings.interval_secs.saturating_sub(60).max(60);
                                    this.settings.save();
                                    cx.notify();
                                },
                            )))
                            .child(
                                div().flex().items_center().justify_center().text_sm().text_color(rgb(TEXT)).w(px(64.0))
                                    .child(label),
                            )
                            .child(step_button("int-inc", "+").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.settings.interval_secs =
                                        (this.settings.interval_secs + 60).min(3600);
                                    this.settings.save();
                                    cx.notify();
                                },
                            ))),
                    )
            })
            .child(div().h(px(1.0)).w_full().bg(rgb(BORDER)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(TEXT)).child("全屏程序时跳过"))
                    .child(
                        div()
                            .id("skip-fs")
                            .child(switch(settings.skip_fullscreen))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.skip_fullscreen = !this.settings.skip_fullscreen;
                                this.settings.save();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(TEXT)).child("整理时清空剪贴板"))
                    .child(
                        div()
                            .id("clear-clip")
                            .child(switch(settings.clear_clipboard))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.clear_clipboard = !this.settings.clear_clipboard;
                                this.settings.save();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(TEXT)).child("关闭按钮行为"))
                    .child(
                        div()
                            .id("close-behavior")
                            .flex()
                            .items_center()
                            .px_2()
                            .py_1()
                            .rounded_full()
                            .bg(rgb(SOFT))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .text_xs()
                            .text_color(rgb(TEXT))
                            .child(if settings.close_to_tray {
                                "隐藏到托盘"
                            } else {
                                "直接退出"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.close_to_tray = !this.settings.close_to_tray;
                                winmem::set_close_to_tray(this.settings.close_to_tray);
                                this.settings.save();
                                this.push_log(format!(
                                    "关闭按钮：{}",
                                    if this.settings.close_to_tray {
                                        "隐藏到托盘"
                                    } else {
                                        "直接退出"
                                    }
                                ));
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(TEXT)).child("开机自启"))
                    .child(
                        div()
                            .id("autostart")
                            .child(switch(settings.autostart))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let target = !this.settings.autostart;
                                match winmem::set_autostart(target) {
                                    Ok(()) => {
                                        this.settings.autostart = target;
                                        this.settings.save();
                                        this.push_log(format!(
                                            "开机自启已{}",
                                            if target { "开启" } else { "关闭" }
                                        ));
                                    }
                                    Err(err) => this.push_log(format!("开机自启设置失败：{err}")),
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if armed { rgb(AMBER) } else { rgb(MUTED) })
                    .child(if armed {
                        "自动整理待命中（等空闲回升解除）"
                    } else if settings.auto_enabled {
                        "自动整理已开启"
                    } else {
                        "自动整理未开启"
                    }),
            );

        // ---- 日志 ----
        let mut log_list = div().flex().flex_col().gap_1();
        if self.logs.is_empty() {
            log_list = log_list.child(div().text_xs().text_color(rgb(MUTED)).child("暂无记录"));
        } else {
            for line in self.logs.iter().take(5) {
                log_list = log_list.child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(format!("· {line}")),
                );
            }
        }
        let log_card = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("最近记录"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(format!("共 {} 条", self.logs.len())),
                    ),
            )
            .child(log_list);

        // ---- 底部状态栏 ----
        let refresh = settings.refresh_secs;
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .px_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_full()
                            .bg(if admin { rgb(0xdcfce7) } else { rgb(0xfef3c7) })
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if admin { rgb(GREEN) } else { rgb(AMBER) })
                                    .child(if admin { "管理员权限" } else { "标准权限" }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(format!(
                                "自身 {:.1} MB",
                                self.self_ws as f64 / 1_048_576.0
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(format!("累计释放 {}", fmt_bytes(self.total_freed.max(0) as u64))),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child("v0.2.1")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(rgb(MUTED)).child("刷新频率"))
                    .child(step_button("refresh-dec", "−").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.refresh_secs = match this.settings.refresh_secs {
                                10 => 5,
                                5 => 2,
                                2 => 1,
                                _ => 1,
                            };
                            this.settings.save();
                            cx.notify();
                        },
                    )))
                    .child(
                        div().flex().items_center().justify_center().text_xs().text_color(rgb(TEXT)).w(px(48.0))
                            .child(format!("{refresh} 秒")),
                    )
                    .child(step_button("refresh-inc", "+").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.refresh_secs = match this.settings.refresh_secs {
                                1 => 2,
                                2 => 5,
                                _ => 10,
                            };
                            this.settings.save();
                            cx.notify();
                        },
                    ))),
            );

        let right_col = div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(330.0))
            .child(auto_card)
            .child(log_card);

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .child(titlebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .p_3()
                    .gap_3()
                    .child(metrics)
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .flex_1()
                            .child(areas_card)
                            .child(right_col),
                    )
                    .child(footer),
            )
    }
}
