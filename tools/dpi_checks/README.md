# dpi_checks

`src/dpi.rs` 纯函数 `dpi_scale`（DPI → 界面缩放系数，含 [0.75, 3.0] 夹取）的本地校验。
`dpi_checks.rs` 通过 `include!("../../src/dpi.rs")` 引入仓库真实源码，不在此复制一份等价实现。

## 为什么不能放进 `cargo test`

本 crate 只对 Windows target（`x86_64-pc-windows-gnu`）编译；`src/winapi.rs` 的 `extern` 块链接
kernel32 / user32 / iphlpapi 等系统库，host Linux 侧 `cargo test` / `cargo build` 会在链接阶段失败。
`dpi.rs` 本身不依赖任何 Windows 类型，所以这里用 `rustc` 独立编译这份 harness，绕开整仓 Windows 构建。

## 怎么跑

```bash
bash tools/dpi_checks/run.sh
```

脚本用 `rustc --edition 2021 -O` 编译到临时路径再执行；退出码写入日志文件、不被管道吞掉。
通过时末尾打印 `ALL DPI CHECKS PASSED`，每条断言的折算结果逐条输出。
