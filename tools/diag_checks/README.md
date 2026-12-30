# diag_checks

`src/diagnose.rs` 纯函数（版本串、DPI 感知状态、显示器 DPI/缩放、刷新间隔、构建目标文案）的本地校验。
`diag_checks.rs` 通过 `include!("../../src/diagnose.rs")` 与 `include!("../../src/dpi.rs")`
引入仓库真实源码，不在此复制一份等价实现。

## 为什么不能放进 `cargo test`

本 crate 只对 Windows target（`x86_64-pc-windows-gnu`）编译；`src/winapi.rs` 的 `extern` 块链接
kernel32 / user32 / iphlpapi 等系统库，host Linux 侧 `cargo test` / `cargo build` 会在链接阶段失败。
`diagnose.rs` 本身不依赖任何 Windows 类型，所以这里用 `rustc` 独立编译这份 harness，绕开整仓 Windows 构建。

## 怎么跑

```bash
bash tools/diag_checks/run.sh
```

脚本用 `rustc --edition 2021 -O` 编译到临时路径再执行；退出码写入日志文件、不被管道吞掉。
通过时末尾打印 `ALL DIAG CHECKS PASSED`，每条断言的文案结果逐条输出。

## 口径说明

- `format_version` 吃编译期版本串参数：harness 传 `"1.0.15"` / `""` 两条，函数本身不读环境变量。
- `format_target` 只验格式（非空、含 ` · ` 分隔符），不断言具体架构/系统串；host 上读到的是 host 环境。
- `assemble_diag` 校验拼装文本：首行标识、五条逐项命中、CR-LF 分行、6 行结构、无尾随换行；不复测 formatter 内部逻辑。
- `assemble_diag_with_net`：`net_unreliable=false` 逐字节等于 `assemble_diag`；`true` 时末尾追加一条网络不可信行，行数 6 → 7。
- Windows 侧解析（`GetProcessDpiAwareness` / `GetDpiForWindow` / 剪贴板写入）不在本 harness 覆盖范围，真机表现未验证。
