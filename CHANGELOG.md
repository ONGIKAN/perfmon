# Changelog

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
