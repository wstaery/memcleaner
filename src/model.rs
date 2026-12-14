//! 内存区域定义、整理执行与设置持久化。

use std::path::PathBuf;
use std::time::Instant;

use crate::winmem::{self, MemStats};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    WorkingSet,
    SystemFileCache,
    ModifiedPageList,
    StandbyList,
    StandbyListLowPriority,
    CombinedPageList,
    RegistryCache,
    ModifiedFileCache,
}

impl Area {
    pub const ALL: [Area; 8] = [
        Area::WorkingSet,
        Area::SystemFileCache,
        Area::ModifiedPageList,
        Area::StandbyList,
        Area::StandbyListLowPriority,
        Area::CombinedPageList,
        Area::RegistryCache,
        Area::ModifiedFileCache,
    ];

    pub fn index(self) -> usize {
        match self {
            Area::WorkingSet => 0,
            Area::SystemFileCache => 1,
            Area::ModifiedPageList => 2,
            Area::StandbyList => 3,
            Area::StandbyListLowPriority => 4,
            Area::CombinedPageList => 5,
            Area::RegistryCache => 6,
            Area::ModifiedFileCache => 7,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Area::WorkingSet => "工作集",
            Area::SystemFileCache => "系统文件缓存",
            Area::ModifiedPageList => "已修改页列表",
            Area::StandbyList => "备用列表",
            Area::StandbyListLowPriority => "备用列表（低优先级）",
            Area::CombinedPageList => "组合页列表",
            Area::RegistryCache => "注册表缓存",
            Area::ModifiedFileCache => "已修改文件缓存",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Area::WorkingSet => "清空所有进程与系统的工作集",
            Area::SystemFileCache => "回收 Windows 自身占用的文件缓存",
            Area::ModifiedPageList => "把尚未落盘的脏页写回磁盘",
            Area::StandbyList => "丢弃全部缓存页，释放最多（会掉缓存）",
            Area::StandbyListLowPriority => "只丢弃低价值缓存，最温和",
            Area::CombinedPageList => "回收内存合并页（Windows 8+）",
            Area::RegistryCache => "刷新注册表配置单元缓存（8.1+）",
            Area::ModifiedFileCache => "刷新各固定磁盘卷的写缓存",
        }
    }

    pub fn run(self) -> Result<String, String> {
        match self {
            Area::WorkingSet => winmem::empty_working_sets(),
            Area::SystemFileCache => winmem::empty_system_file_cache(),
            Area::ModifiedPageList => winmem::flush_modified_list(),
            Area::StandbyList => winmem::purge_standby_list(),
            Area::StandbyListLowPriority => winmem::purge_standby_list_low(),
            Area::CombinedPageList => winmem::combine_page_list(),
            Area::RegistryCache => winmem::flush_registry_cache(),
            Area::ModifiedFileCache => winmem::flush_volume_cache(),
        }
    }
}

pub struct RunResult {
    pub freed_bytes: i64,
    pub after: MemStats,
}

/// 执行一次整理；每条结果通过 `on_line` 实时抛出，便于界面逐条展示
pub fn run(
    areas: &[Area],
    clear_clipboard: bool,
    mut on_line: impl FnMut(String),
) -> RunResult {
    let before = winmem::stats();

    for &area in areas {
        let t0 = Instant::now();
        let line = match area.run() {
            Ok(msg) => format!(
                "{} · {}（{:.2}s）",
                area.label(),
                msg,
                t0.elapsed().as_secs_f64()
            ),
            Err(err) => format!("{} · 失败：{}", area.label(), err),
        };
        on_line(line);
    }

    if clear_clipboard {
        let line = match winmem::clear_clipboard() {
            Ok(()) => "清空剪贴板 · 已清空".to_string(),
            Err(err) => format!("清空剪贴板 · {err}"),
        };
        on_line(line);
    }

    let after = winmem::stats();
    RunResult {
        freed_bytes: after.avail as i64 - before.avail as i64,
        after,
    }
}

// ---------- 设置 ----------

pub struct Settings {
    pub areas: [bool; 8],
    pub auto_enabled: bool,
    /// 空闲内存低于该百分比时触发自动整理（软媒：当物理内存小于 X% 时整理）
    pub start_below: u32,
    /// 空闲内存高于该百分比后解除，避免反复触发（软媒的第二个阈值）
    pub stop_above: u32,
    /// 两次自动整理之间的最小间隔（秒）
    pub interval_secs: u64,
    pub skip_fullscreen: bool,
    pub clear_clipboard: bool,
    /// 点关闭按钮：true = 隐藏到托盘，false = 直接退出
    pub close_to_tray: bool,
    /// 开机自启（HKCU Run）
    pub autostart: bool,
    /// 采样/刷新间隔（秒）
    pub refresh_secs: u64,
    /// 窗口置顶
    pub topmost: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            areas: [true, true, true, true, false, true, false, false],
            auto_enabled: false,
            start_below: 20,
            stop_above: 40,
            interval_secs: 300,
            skip_fullscreen: true,
            clear_clipboard: false,
            close_to_tray: true,
            autostart: false,
            refresh_secs: 1,
            topmost: false,
        }
    }
}

impl Settings {
    pub fn area(&self, area: Area) -> bool {
        self.areas[area.index()]
    }

    pub fn toggle(&mut self, area: Area) {
        let i = area.index();
        self.areas[i] = !self.areas[i];
    }

    pub fn selected_areas(&self) -> Vec<Area> {
        Area::ALL
            .iter()
            .copied()
            .filter(|a| self.areas[a.index()])
            .collect()
    }

    pub fn selected_count(&self) -> usize {
        self.areas.iter().filter(|v| **v).count()
    }

    pub fn config_path() -> PathBuf {
        let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(base).join("MemCleaner").join("settings.ini")
    }

    pub fn load() -> Self {
        let mut s = Self::default();
        let Ok(text) = std::fs::read_to_string(Self::config_path()) else {
            return s;
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "areas" => {
                    let mut idx = 0;
                    for ch in value.chars() {
                        if idx >= 8 {
                            break;
                        }
                        s.areas[idx] = ch == '1';
                        idx += 1;
                    }
                }
                "auto_enabled" => s.auto_enabled = value == "1",
                "start_below" => s.start_below = value.parse().unwrap_or(s.start_below),
                "stop_above" => s.stop_above = value.parse().unwrap_or(s.stop_above),
                "interval_secs" => s.interval_secs = value.parse().unwrap_or(s.interval_secs),
                "skip_fullscreen" => s.skip_fullscreen = value == "1",
                "clear_clipboard" => s.clear_clipboard = value == "1",
                "close_to_tray" => s.close_to_tray = value == "1",
                "autostart" => s.autostart = value == "1",
                "refresh_secs" => s.refresh_secs = value.parse().unwrap_or(s.refresh_secs),
                "topmost" => s.topmost = value == "1",
                _ => {}
            }
        }
        if s.refresh_secs == 0 || s.refresh_secs > 10 {
            s.refresh_secs = 1;
        }
        // 保证双阈值单调，避免设置成互相打架的值
        if s.stop_above <= s.start_below {
            s.stop_above = (s.start_below + 10).min(95);
        }
        s
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let areas: String = self
            .areas
            .iter()
            .map(|v| if *v { '1' } else { '0' })
            .collect();
        let text = format!(
            "areas={areas}\nauto_enabled={}\nstart_below={}\nstop_above={}\ninterval_secs={}\nskip_fullscreen={}\nclear_clipboard={}\nclose_to_tray={}\nautostart={}\nrefresh_secs={}\ntopmost={}\n",
            if self.auto_enabled { 1 } else { 0 },
            self.start_below,
            self.stop_above,
            self.interval_secs,
            if self.skip_fullscreen { 1 } else { 0 },
            if self.clear_clipboard { 1 } else { 0 },
            if self.close_to_tray { 1 } else { 0 },
            if self.autostart { 1 } else { 0 },
            self.refresh_secs,
            if self.topmost { 1 } else { 0 },
        );
        let _ = std::fs::write(path, text);
    }
}

pub fn fmt_bytes(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 1.0 {
        format!("{gb:.2} GB")
    } else {
        format!("{:.0} MB", bytes as f64 / 1_048_576.0)
    }
}

pub fn fmt_mb(bytes: i64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{mb:+.0} MB")
    }
}
