# Changelog

## v1.0.2 — 2026-12-18

### 修复 / 加固
- **P2-01 配置 / 日志写盘失败可见化**：`App` 新增 `config_failed` 标志；`save_config` 改为返回 `bool`，四个调用点（菜单操作、左键抬起、双击、退出）按写盘结果置位 / 清除；托盘 tip 在失败时追加「（配置未保存）」；右键菜单在退出项前插入一条 `MF_GRAYED` 不可点条目，文案指向 `%TEMP%\perfmon_panic.log`；`log_config_failure` 不再用 `let _ =` 吞掉写日志错误；panic hook 由截断写改为追加写，避免覆盖此前配置失败留痕。（`src/main.rs`）
- **P2-03 开机自启写入结果与菜单勾选态脱钩修复**：`set_autostart` 改为返回 `bool`，校验 `RegOpenKeyExW` / `RegSetValueExW` / `RegDeleteValueW` 返回值（`ERROR_SUCCESS` 为 0）；写入失败时菜单勾选态不翻转，并复用 P2-01 的失败提示通道；自启写入成功后清除 `config_failed` 失败标志，避免历史失败提示残留。注册表键路径、键名与双引号格式一字未改。（`src/main.rs`）
- **P2-04 物理盘枚举上限 0..8 → 0..16**：多于 8 块物理盘的工作站 / 存储扩展机不再漏采第 9 块及以后盘位；句柄仍由 `Sampler::drop` 统一遍历关闭。（`src/metrics.rs`）

### 文档 / 注释
- **P2-02 注释订正**：`on_timer` 注释中「稳定于 1.87」写全为「自 Rust 1.87.0 起稳定」，仅改注释文字，未改代码逻辑。（`src/main.rs`）

### 未验证项（Windows 真机行为一律未验证）
- 受限目录 / 只读 `%APPDATA%` 下 tip 与菜单失败条目的实际呈现、`perfmon_panic.log` 留痕内容，未在 Windows 真机验证。
- 注册表写入失败（如 Run 键权限只读）时勾选态回退行为，未在 Windows 真机验证。
- 多于 8 块物理盘环境下的盘位覆盖与 I/O 统计，未在真机验证。
- 本机交叉编译产物（`perfmon.exe`）：358,912 字节，sha256 `d2af3261d65667a64af0e41703e9d667589a3cc9e4ff780486ba2ce1645dca2b`（x86_64-pc-windows-gnu，release；链接阶段有一条 mingw 基线噪声 `corrupt .drectve at end of def file`，可接受，非告警修复）。产物仅在本机交叉编译通过，未在 Windows 真机运行验证。

### 未在本轮处理
- P2-05 网络 32 位计数器回绕（待 `MIB_IF_ROW2` / `GetIfEntry2`）、P2-06 菜单双弹；P04 DPI lParam 校正、P10 QPC 计时、P11 注册表类型校验、P12 排序文案继续顺延。

## v1.0.1 — 2026-12-18

### 修复
- **P01 自启动注册表值加引号**：`set_autostart` 写入 Run 键时在可执行路径首尾补双引号，含空格/括号的路径（如 `C:\Program Files\...`）开机自启不再被空格截断解析。（`src/main.rs`）
- **P02 单实例互斥体拦截创建失败**：`CreateMutexW` 返回 NULL 不再被条件短路绕过，弹窗提示并退出；已存在实例 / 创建失败两条提前 return 路径显式 `CloseHandle` 关闭互斥句柄。主实例（正常运行路径）的互斥句柄不做显式关闭，随进程退出由 OS 回收。（`src/main.rs`）
- **P03 磁盘枚举单盘失败不拖累其余盘**：`open_disks` 枚举物理盘时，首个失败由 `break` 改为 `continue`，逐盘独立成败。（`src/metrics.rs`）
- **P06 GPU 历史曲线不再补零**：GPU 为 `None` 时不向历史曲线推进 0.0；历史为空则跳过该帧，否则沿用上一帧值，避免曲线掉零断崖。（`src/metrics.rs`）
- **P07 配置写盘失败留痕**：目录创建与配置写入失败不再 `let _ =` 静默丢弃，追加到 `%TEMP%\perfmon_panic.log` 留痕。（`src/main.rs`）

### 文档
- **P09 README 对齐**：删除代码中不存在的「CPU 功耗估算」表述（实现仅含 GPU 功耗）。（`README.md`）

### 未在本轮处理
- P04 DPI lParam 校正、P05 `MIB_IF_ROW2` 64 位计数器、P08 菜单双弹、P10 QPC 计时、P11 注册表类型校验、P12 排序文案。
