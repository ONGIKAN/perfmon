# PerfMon

**零依赖的 Windows 悬浮系统性能监控器** — 单个 exe，约 353 KiB（Release 构建实测 361,472 字节），无渲染循环、无后台线程、无第三方库。

<img src="docs/screenshot.png" width="360" alt="PerfMon 截图">

## 特性

| 模块 | 说明 |
| --- | --- |
| **CPU 处理器** | 总占用率 + 每核占用 + 实时占用直方图（历史曲线），显示逻辑核心数与当前频率 |
| **内存** | 已用 / 总量 + 百分比 + 进度条，显示可用内存与已缓存 |
| **GPU** | 通过 NVML 读取占用率、显存、温度、功耗、风扇转速、核心/显存频率 |
| **磁盘** | 各分卷已用 / 总量、读写速率与历史曲线 |
| **网络** | 上下行实时速率、历史曲线、网卡与链路速率 |
| **进程 TOP 5** | 按 CPU 占用排序的前 5 名进程及其内存占用 |
| **杂项** | 开机时长、进程/线程/句柄数、电量与电源来源 |

## 使用

1. 从 [Releases](../../releases) 下载 `PerfMon.exe`，双击运行，无需安装。
2. 窗口默认出现在屏幕右上角，可随处拖动。

| 操作 | 效果 |
| --- | --- |
| 左键拖动 | 移动窗口（位置自动记忆） |
| 双击窗口 | 完整 / 精简模式切换 |
| 右键窗口 | 菜单：刷新间隔、模块开关、置顶、开机自启、重置位置、关于、退出 |
| 托盘左键 | 显示 / 隐藏（隐藏时停止采样，几乎不耗电） |
| 托盘右键 | 同上菜单 |

菜单项：

- **刷新间隔** — 0.5 秒 / 1 秒（推荐）/ 2 秒 / 5 秒（最省电）
- **精简模式** — 只保留核心指标
- **GPU 监控 (NVML)** — 需要 NVIDIA 显卡与驱动
- **磁盘 I/O 统计** — 需要以管理员身份运行
- **窗口置顶** — 始终在其他窗口之上
- **开机自启** — 写入 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
- **重置位置** — 回到屏幕右上角

## 设计

- **纯 Win32 + GDI**，手写 FFI 绑定（`src/winapi.rs`），**无任何外部 crate**。
- **分层窗口**（`WS_EX_LAYERED`）直接贴位图，无闪烁。
- **事件驱动**：所有采样由 `SetTimer` 驱动，空闲时不渲染、不占 CPU；进程以 `BELOW_NORMAL_PRIORITY_CLASS` 运行。
- **无后台线程**：增量计数器（CPU 时间、磁盘/网络字节）在主线程采样即可。
- **DPI 感知**：使用 Per-Monitor V2。缩放变化时重建绘图资源，并按系统的建议矩形（`WM_DPICHANGED` 的 `lParam`）把窗口摆到新显示器上的建议位置；建议宽高不采纳，高度仍由内容自适应。
- **配置持久化**：`%APPDATA%\RustPerfMonitor\config.ini` 保存窗口位置与各项开关。
- **单实例**：命名互斥体防止重复启动。

## 构建

需要 Rust 1.70+（仅 Windows 目标，无外部依赖）。

```bash
git clone <this-repo>
cd perfmon
cargo build --release
```

产物：`target/release/perfmon.exe`（`Cargo.toml` 中已启用 `opt-level="z"`、LTO、strip，实测 361,472 字节 / 约 353.0 KiB）。

## 兼容性

- Windows 10 / 11（x64）。需要 Vista+ 的 API，但仅针对 10/11 测试。
- GPU 模块依赖 `nvml.dll`（随 NVIDIA 驱动安装）；缺失时 GPU 段不隐藏，标题显示「未检测到 NVIDIA GPU」并提示 NVML 不可用（非 N 卡 / 驱动未装）。
- 磁盘 I/O 统计需要管理员权限；未取得权限时该段不隐藏，标题显示「I/O 统计需管理员权限」；菜单关闭时标题显示「磁盘 I/O 已关闭（菜单可开启）」。

## 许可

MIT + NO CLAUDE License (MITNC-1.0)，见 [LICENSE](LICENSE)。
