# MemCleaner

一个用 **Rust + GPUI** 写的轻量级 Windows 内存整理工具：原生系统调用、心跳曲线可视化、双阈值自动整理、托盘常驻。
A lightweight Windows memory cleaner built with **Rust + GPUI**: native system calls, heartbeat charts, hysteresis-based auto trim, and a tray-first workflow.

[简体中文](#zh) · [English](#en)

![MemCleaner 界面 / UI](assets/screenshot.png)

---

<a id="zh"></a>

## 简体中文

### 这是什么

MemCleaner 把「内存整理」这件小事做得干净利落：不装驱动、不写系统服务、只有一个可执行文件，
用 Windows 自己的内存管理接口让工作集与缓存重新变得「可回收」。
界面上有四条实时心跳曲线，什么时候该整理一眼就能看出来。

程序行为以 [WinMemoryCleaner](https://github.com/IgorMundstein/WinMemoryCleaner) 为基准实现，
并补上了国内用户熟悉的三个细节：全屏程序时跳过、双阈值自动整理、整理时可选清空剪贴板。

### 功能

- **8 个可整理区域**，逐个可勾选，逐条显示执行结果与耗时
  - 工作集（清空所有进程与系统的工作集）
  - 系统文件缓存（回收 Windows 自身占用的文件缓存）
  - 已修改页列表（把尚未落盘的脏页写回磁盘）
  - 备用列表（丢弃全部缓存页，释放最多，会掉缓存）
  - 备用列表（低优先级，只丢弃低价值缓存，最温和）
  - 组合页列表（回收内存合并页，Windows 8+）
  - 注册表缓存（刷新注册表配置单元缓存，8.1+）
  - 已修改文件缓存（刷新各固定磁盘卷的写缓存）
- **四条心跳图**：物理内存使用率、可用内存、系统文件缓存、提交内存，窗口内自动缩放 + 单调三次插值平滑
- **双阈值自动整理**：空闲低于设定值才开始，回到另一设定值以上才重新待命，不在阈值附近反复横跳，并遵守最小间隔
- **全屏程序时跳过**：全屏看片或打游戏时不会被打断
- **整理时清空剪贴板**：可选，顺手带走残留的内存
- **托盘常驻**：关闭按钮可设置「隐藏到托盘」或「直接退出」，托盘双击 / 右键菜单都能回来
- **窗口置顶、开机自启**（写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`）
- **配置即时落盘**：界面上的每一次改动都会写回 `%APPDATA%\MemCleaner\settings.ini`
- **轻量**：启动 12 秒后自我裁剪工作集，常驻内存约 17 MB

### 截图

| 主界面 | 说明 |
| --- | --- |
| ![主界面](assets/screenshot.png) | 四张心跳卡片、8 个区域勾选、右侧自动整理设置、底部状态栏 |

### 技术实现

- **语言 / 框架**：Rust 2024 edition + [`gpui`](https://crates.io/crates/gpui) 0.3 / `gpui_platform` 0.3（需要 nightly 工具链）
- **系统调用**：直接 FFI，不引入 `windows` crate
  - 内存信息：`GlobalMemoryStatusEx`、`GetPerformanceInfo`
  - 整理动作：`NtSetSystemInformation` 的 `SystemMemoryListInformation(0x50)`、`SystemFileCacheInformation(0x15)`、
    `SystemCombinePhysicalMemoryInformation(0x82)`、`SystemRegistryReconciliationInformation(0x9B)`，以及卷缓存 `FSCTL_DISCARD_VOLUME_CACHE`
  - 其他：`Shell_NotifyIconW`（托盘）、`SetProcessWorkingSetSize`（自我裁剪）、注册表 API（开机自启）
- **界面**：自绘标题栏（`app_owns_titlebar_drag`），浅色主题；心跳图用 Fritsch–Carlson 单调三次插值 + 曲线下面积填充
- **依赖补丁**：`gpui-macros` 0.3 用到了 nightly 才稳定的 `trim_prefix`，仓库内 `vendor/gpui-macros` 是改成等价写法的本地副本

### 目录结构

```
memcleaner/
├─ src/
│  ├─ main.rs       程序入口、资源（图标 / SVG）注入、窗口与托盘初始化
│  ├─ ui.rs         GPUI 界面：标题栏、心跳图、区域列表、设置卡片、状态栏
│  ├─ model.rs      内存区域定义、整理流程编排、配置读写
│  └─ winmem.rs     Windows 原生接口封装（内存 / 窗口 / 托盘 / 注册表）
├─ assets/          icon.ico、icon64.png、screenshot.png
├─ vendor/          gpui-macros 本地补丁副本
└─ tools/           apply-icon.ps1（给 release exe 写入图标）
```

### 构建

环境要求：Windows 10 / 11、[Rust](https://rustup.rs/)（需要 nightly）、PowerShell 7（可选，用于写图标）。

```powershell
rustup toolchain install nightly

# 编译
cargo +nightly build --release

# 可选：把 assets/icon.ico 写进 exe（会临时下载 rcedit）
pwsh -File tools/apply-icon.ps1

# 产物
# target\release\memcleaner.exe
```

直接运行 `memcleaner.exe` 即可；以管理员身份运行才能成功整理工作集、系统文件缓存等需要提升权限的区域。

### 配置

配置文件：`%APPDATA%\MemCleaner\settings.ini`，界面改动即时保存，也可手工编辑后重启程序。

| 键 | 含义 | 默认值 |
| --- | --- | --- |
| `areas` | 8 个区域的勾选状态，按位排列的 `0` / `1` | `11110100` |
| `auto_enabled` | 是否开启自动整理 | `0` |
| `start_below` | 空闲内存低于该百分比时开始整理 | `20` |
| `stop_above` | 空闲内存回到该百分比以上时解除待命 | `40` |
| `interval_secs` | 两次自动整理之间的最小间隔（秒） | `300` |
| `skip_fullscreen` | 全屏程序时跳过自动整理 | `1` |
| `clear_clipboard` | 整理时清空剪贴板 | `0` |
| `close_to_tray` | 关闭按钮行为：`1` 隐藏到托盘，`0` 直接退出 | `1` |
| `autostart` | 开机自启 | `0` |
| `refresh_secs` | 采样刷新间隔（秒，1–10） | `1` |
| `topmost` | 窗口置顶 | `0` |

### 说明

- 只支持 Windows；macOS / Linux 上无法编译。
- 「备用列表」整理会丢掉系统缓存，整理后首次打开程序可能略慢，属于正常现象。
- 本仓库暂未附带 `LICENSE` 文件；如需复用代码，请先开 issue 联系作者。

### 致谢

这个项目站在几个很棒的实现之上：

- **[WinMemoryCleaner](https://github.com/IgorMundstein/WinMemoryCleaner)** — 内存区域划分与 `NtSetSystemInformation` 调用方式的基准实现，本项目的整理逻辑与之一致。
- **软媒内存整理** — 「全屏程序时跳过」「双阈值滞回自动整理」「整理时清空剪贴板」三个产品细节的灵感来源。
- **[Argus](https://github.com/Ray-lea/Argus)** — 界面布局与心跳曲线实现的参考，包括 Fritsch–Carlson 单调三次插值与曲线下面积填充的写法。
- **[GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)**（Zed Industries）— 提供整个界面框架。

---

<a id="en"></a>

## English

### What it is

MemCleaner does one small thing well: it makes Windows memory reclaimable again — no driver, no service,
a single executable, and a UI that shows you exactly when it matters.

Behavior is modelled on [WinMemoryCleaner](https://github.com/IgorMundstein/WinMemoryCleaner),
with three product details added on top: skip when a fullscreen app is running, hysteresis-based auto trim,
and an optional clipboard wipe during cleanup.

### Features

- **8 memory areas**, individually selectable, with per-area result and timing
  - Working set — empties working sets of all processes and the system
  - System file cache — reclaims file cache held by Windows itself
  - Modified page list — flushes dirty pages to disk
  - Standby list — purges all cached pages, frees the most (caches get cold)
  - Standby list (low priority) — drops only low-value cache, the gentlest option
  - Combined page list — reclaims combined memory pages (Windows 8+)
  - Registry cache — flushes registry hive cache (8.1+)
  - Modified file cache — flushes write cache of fixed volumes
- **Four heartbeat charts**: physical memory usage, available memory, system file cache, commit charge —
  auto-scaled to the window, smoothed with monotone cubic interpolation
- **Hysteresis auto trim**: starts when free memory drops below a threshold, re-arms only after it climbs back above
  another threshold, with a minimum interval between runs
- **Skip when fullscreen**: never interrupts a video or a game
- **Optional clipboard wipe** during cleanup
- **Tray-first workflow**: the close button can hide to tray or exit; double-click or the tray menu brings it back
- **Always on top, run at startup** (writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)
- **Settings persisted immediately** on every UI change to `%APPDATA%\MemCleaner\settings.ini`
- **Lightweight**: trims its own working set 12 seconds after launch; ~17 MB resident

### Screenshot

![Main window](assets/screenshot.png)

### How it works

- **Rust 2024 edition + [`gpui`](https://crates.io/crates/gpui) 0.3 / `gpui_platform` 0.3** (nightly toolchain required)
- **Direct Win32 FFI**, no `windows` crate:
  - Memory info: `GlobalMemoryStatusEx`, `GetPerformanceInfo`
  - Trim actions: `NtSetSystemInformation` with `SystemMemoryListInformation(0x50)`, `SystemFileCacheInformation(0x15)`,
    `SystemCombinePhysicalMemoryInformation(0x82)`, `SystemRegistryReconciliationInformation(0x9B)`,
    plus `FSCTL_DISCARD_VOLUME_CACHE`
  - Misc: `Shell_NotifyIconW` (tray), `SetProcessWorkingSetSize` (self trim), registry APIs (autostart)
- **UI**: custom-drawn titlebar, light theme; charts use Fritsch–Carlson monotone tangents with an area fill
- **Patch**: `gpui-macros` 0.3 relies on the nightly-only `trim_prefix`, so `vendor/gpui-macros` holds an equivalent local copy

### Layout

```
memcleaner/
├─ src/
│  ├─ main.rs       entry point, asset (icon / SVG) injection, window and tray setup
│  ├─ ui.rs         GPUI views: titlebar, heartbeat charts, area list, settings, status bar
│  ├─ model.rs      area definitions, trim orchestration, settings load/save
│  └─ winmem.rs     Win32 bindings (memory, window, tray, registry)
├─ assets/          icon.ico, icon64.png, screenshot.png
├─ vendor/          local gpui-macros patch
└─ tools/           apply-icon.ps1 (writes the icon into the release exe)
```

### Build

Requirements: Windows 10 / 11, [Rust](https://rustup.rs/) with nightly, optionally PowerShell 7.

```powershell
rustup toolchain install nightly

cargo +nightly build --release

# optional: embed assets/icon.ico into the exe (downloads rcedit on first run)
pwsh -File tools/apply-icon.ps1

# output: target\release\memcleaner.exe
```

Run `memcleaner.exe` directly. Run it as administrator to successfully trim the areas that require elevation
(working sets, system file cache, …).

### Configuration

`%APPDATA%\MemCleaner\settings.ini` — saved on every UI change, and editable by hand.

| Key | Meaning | Default |
| --- | --- | --- |
| `areas` | Selected areas as an 8-character `0` / `1` mask | `11110100` |
| `auto_enabled` | Enable automatic trimming | `0` |
| `start_below` | Start trimming when free memory falls below this percentage | `20` |
| `stop_above` | Re-arm when free memory climbs above this percentage | `40` |
| `interval_secs` | Minimum seconds between automatic trims | `300` |
| `skip_fullscreen` | Skip automatic trims while a fullscreen app runs | `1` |
| `clear_clipboard` | Wipe the clipboard during cleanup | `0` |
| `close_to_tray` | Close button: `1` hide to tray, `0` exit | `1` |
| `autostart` | Run at Windows startup | `0` |
| `refresh_secs` | Sampling interval in seconds (1–10) | `1` |
| `topmost` | Keep the window always on top | `0` |

### Notes

- Windows only; it does not build on macOS or Linux.
- Purging the standby list drops cached pages, so the next launch of an app may feel slower for a moment.
- This repository currently ships without a `LICENSE` file; please open an issue before reusing the code.

### Credits

Standing on the shoulders of:

- **[WinMemoryCleaner](https://github.com/IgorMundstein/WinMemoryCleaner)** — the reference for memory area definitions and the
  `NtSetSystemInformation` call sequences this project follows.
- **Ruanmei Memory Cleaner (软媒内存整理)** — inspiration for skipping fullscreen apps, hysteresis auto trim, and the clipboard wipe.
- **[Argus](https://github.com/Ray-lea/Argus)** — reference for the layout and the heartbeat chart implementation,
  including the Fritsch–Carlson monotone interpolation and area fill.
- **[GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)** by Zed Industries — the entire UI framework.
