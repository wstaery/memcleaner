// 以 GUI 子系统运行，避免弹出控制台窗口
#![windows_subsystem = "windows"]

mod model;
mod ui;
mod winmem;

use std::borrow::Cow;

use gpui::{
    px, size, App, AppContext, AssetSource, Bounds, Result, SharedString, TaskExt,
    TitlebarOptions, WindowBounds, WindowOptions,
};
use ui::MemApp;

/// 应用图标（多尺寸 ICO，运行时用于窗口，打包后用于 exe）
const ICON: &[u8] = include_bytes!("../assets/icon.ico");
// 标题栏里显示的图标（与任务栏/exe 同源）
const ICON_PNG: &[u8] = include_bytes!("../assets/icon64.png");

// 置顶图标（lucide pin），未激活为灰色描边，激活为蓝色填充
const PIN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#6b7280" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>"##;
const MAXIMIZE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#6b7280" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="2" width="20" height="20" rx="4"/></svg>"##;
const RESTORE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#6b7280" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="15" height="15" rx="3"/><rect x="10" y="10" width="11" height="11" rx="2.5"/></svg>"##;
const PIN_ACTIVE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="#2f6fed" stroke="#2f6fed" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>"##;

struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            "icons/pin.svg" => Some(Cow::Borrowed(PIN_SVG.as_bytes())),
            "icons/pin-active.svg" => Some(Cow::Borrowed(PIN_ACTIVE_SVG.as_bytes())),
            "icons/maximize.svg" => Some(Cow::Borrowed(MAXIMIZE_SVG.as_bytes())),
            "icons/restore.svg" => Some(Cow::Borrowed(RESTORE_SVG.as_bytes())),
            "icons/app.png" => Some(Cow::Borrowed(ICON_PNG)),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![
            SharedString::from("icons/pin.svg"),
            SharedString::from("icons/pin-active.svg"),
            SharedString::from("icons/maximize.svg"),
            SharedString::from("icons/restore.svg"),
            SharedString::from("icons/app.png"),
        ])
    }
}

fn main() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1060.0), px(860.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    // 自绘标题栏，才能把“置顶”按钮放在最小化旁边；
                    // 拖动交给 window_control_area(WindowControlArea::Drag)（WM_NCHITTEST → HTCAPTION）
                    titlebar: Some(TitlebarOptions {
                        title: Some("MemCleaner".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    // 拦截系统关闭（Alt+F4 等）：按设置决定隐藏到托盘还是退出
                    window.on_window_should_close(cx, |_window, _cx| {
                        if winmem::close_to_tray_mode() {
                            winmem::hide_main_window();
                            false
                        } else {
                            true
                        }
                    });
                    cx.new(MemApp::new)
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);

            winmem::apply_window_icon(ICON);
            winmem::start_tray(ICON);
            winmem::trim_self_once(12);
        });
}
