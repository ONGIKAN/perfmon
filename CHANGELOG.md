# Changelog

## v1.0.18 — 2027-01-01

**把「速率不可信」从剪贴板里搬到主界面：数字照旧给，但旁边明确告诉你这条速率不可信。**

v1.0.17 修的 `dwSpeed` 误钳，只在「复制诊断信息」的文本里留了痕迹。可它影响的恰恰是主界面上那个实时速率数字——用户看到的是被实测放行的值，屏幕上却没有任何提示说这张卡的速率可能不准。本轮只动呈现层，采样、聚合、钳制一行没碰。

### 判断链（为什么选这条呈现路径）

逐个候选核过：

- **速率数字后加标记（否决）**：大数字行是双列布局（下行左对齐、上行右对齐，各占 `cw/2`），左对齐列的后缀跟在数字后面，速率一长后缀自己先被 `DT_END_ELLIPSIS` 裁掉，标记反而先消失；两个方向的可信性又是按卡按方向独立维护的，两列各打一个标记语义冗余、只打一列又误导。
- **区段标题右栏括注（否决）**：右栏已经是「链路速率 · n 接口」，半宽、F_TINY、右对齐，没有加高缓冲，同型裁切风险。
- **仅不可信时出现的全宽条件行（采用）**：全宽 `cw`、文案短、截断压力最小，不动既有双列速率行与标题行；false 当帧不画、不占高度，高度由 `self.y` 自然累加，`used_h` 表达式一行没改。
- **紧凑模式**：紧凑体是一个四元组列表循环，插行要改 tuple 形状、改动面大，所以在网络行 value 串尾追纯文本后缀 ` · 不可信`。后缀**只有装得下才出**：按字符预算算，装不下就返回空串——宁可不出标记，也不让省略号把标记吃掉。

### 改了什么

- `src/diagnose.rs`：新增两个纯函数 + 一个常数，不碰 FFI、不读全局、不读时钟、`'static` 常量串零堆分配：
  - `net_unreliable_line(bool) -> Option<&'static str>`：false 返回 `None`（不画该行、不占高度），true 返回固定文案 `速率不可信：已按实测计`。
  - `compact_suffix(bool, down_text, up_text, budget_chars) -> &'static str`：false 或装不下返回 `""`，否则 ` · 不可信`。
  - `pub const NET_CELL_FIXED_CHARS: usize = 7`：紧凑行模板 `↓ {}   ↑ {}` 里的固定字符数（`↓` + 前导空格 + 3 个间隔空格 + `↑` + 尾空格）。harness 里有一条把常数与真实 `format!` 模板绑死的断言，谁改模板忘改常数立刻红。
- `src/ui.rs`：`Render` 新增 `net_line: Option<&'static str>`，`Render::new` 初始化为 `None`；完整模式在会话累计行之后、分隔线之前，`net_line` 为 `Some` 才画（`F_SMALL` + `SUB` 灰字，行高 `px(18)`）。**只在 `m.net_unreliable` 翻转沿重算缓存**，稳定态复用静态串，`Render` 随 DPI 重建时缓存自动归 `None`、首帧重算一次。紧凑模式把 `fmt_rate` 提到循环外算两次后拼一次 `format!`，分配次数与原来「在 `format!` 里直接调两次」完全一致（2 次格式化 + 1 次拼接 = 3 次分配），后缀选择本身只做两次 `chars().count()` 与一次整数比较、零分配。
- `tools/diag_checks/diag_checks.rs`：新增 12 条宏断言（7 类输入 + 模板绑死 + 边界两侧）。
- **红线**：`src/netwrap.rs`、`src/metrics.rs`、`src/main.rs`、`src/winapi.rs`、`src/dpi.rs` 零改动；`ui.rs:850` 的 `used_h` 表达式未改；不新增 FFI、无新依赖、无后台线程、不动 ini / 注册表 / 菜单项。

### 怎么验证

三条 harness 独立进程各跑，退出码全 0：
- `bash tools/netwrap_checks/run.sh` → 0（E1–E15 一条未改）
- `bash tools/diag_checks/run.sh` → 0
- `bash tools/dpi_checks/run.sh` → 0（回归）

断言计数（按**宏调用数**，`assert!` 与 `assert_eq!` 分开���后相加，不是 `grep -c` 行数）：diag `assert_eq!` 20 → 31、`assert!` 35 → 36；netwrap `assert_eq!` 38 → 38、`assert!` 0 → 0。合计 **93 → 105（+12）**。

新增覆盖：P1 `false → None`；P2 `true → Some(固定文案)`；P3 翻转沿序列 `false→true→false→true` 输出全等；P4 速率为 0（`"0 B/s"`）大预算仍出后缀、`false` 出空串；P5 极长速率串 + 小预算 → 空串（不撑破列宽的正面证据）；P6 后缀字符数 `== 6`；P7 文案字符数 `<= 14`（实测 11）；P8 模板绑死 `format!("↓ {}   ↑ {}", "", "")` 字符数 `== NET_CELL_FIXED_CHARS`；P9/P10 边界 `used == budget` 出后缀、`used == budget + 1` 出空串。

紧凑模式字符预算（`col = cw − px(50)`，`per = px(9.5)` 粗估）：96 DPI 100% → 28 字符；120 DPI 125% → 29；144 DPI 150% → 30；192 DPI 200% → 29。**这是估算预算，不是精确像素**，注释里已写明。

`cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` → 退出 0，0 warning。
`cargo build --release --target x86_64-pc-windows-gnu` → 退出 0，唯一一条 `corrupt .drectve at end of def file` 是 mingw 基线噪声（`#[warn(linker_messages)]`），不是 Rust 警告。产物 **368,128 字节**（约 359.5 KiB），sha256 `ec880c6bea8af9f34ae58aa9a6d493fb436cb9921c3d77e00837df9077990a92`。**本机构建不可字节复现**：我实测过——同一批源码、同一个版本号连构两次，尺寸都是 368,128 字节，但 sha256 不同（PE 头里有时间戳/校验和，第二次构建 `385f84a2…` 与第一次 `ec880c6b…` 差在第 137 字节）。所以发布资产取的是**第一次 bump 后构建的那份**（`ec880c6b…`），与上面报的数字同一份文件。

### 行为边界与未验证

- 条件行只在 `net_unreliable == true` 的帧出现，窗口高度随之 +18/+23/+27/+36 px（100/125/150/200%）；不可信状态持续期间不动，恢复后当帧缩回。若真机观感抖动明显，备选是把该行改成常驻（false 时显示「速率正常」），但那会改动稳定态高度，本轮不做。
- **host Linux 无法验证**（如实列）：① 条件行/后缀在真机的实际像素宽度、基线对齐、颜色观感；② 四档 DPI 下字符预算的真实命中率——`px(9.5)` 是混合中英文平均 advance 的粗估，不是 `GetTextExtentPoint32W` 实测；③ 条件行出现/消失时分层窗口高度伸缩是否闪烁或有边缘残留；④ YaHei UI 缺字回退到哪个字体、MiSans 环境下的混排；⑤ `net_unreliable == true` 的真实触发场景（速率撒谎 / 连续 3 帧超 cap）无法在 host 复现，只能真机人为构造；⑥ 紧凑模式后缀若仍被 `DT_END_ELLIPSIS` 裁切，降级口径是紧凑模式不打标、只保留完整模式条件行——这个降级尚未实施，也没在真机确认是否需要。
- 未调用 `GetTextExtentPoint32W` 做精确字宽测量，未新增 FFI；不声称排版在任何 DPI / 字体下都成立。

## v1.0.17 — 2026-12-31

**收掉 `dwSpeed` 误钳这条欠账：网卡速率被报错时，真实流量不再被吞成 0。**

### 判断链（先写清楚，再动手）

逐卡 `wrapping_sub` 之后仍超 cap，单帧读数里能看见的只有 `cur / prev / dwSpeed / dt` 四个量。逐条核过：速率误报偏小（驱动把快链路报成慢速率，官方 `MIB_IFROW` 页 Remarks 也承认 `dwSpeed` 对高速接口可能不正确）、计数器复位/接口 flap、合法一圈回绕被低速率连带误钳、虚拟/隧道/WWAN 计数口径、别名重复计数——**这几种在单帧上不可区分**。已排除：单位换算（`bps·dt_ms/1000/8` 与官方 bps 口径双向核对）、采样间隔滞后（`dt` 偏大时 cap 同步变大，方向是少钳）、首帧无基线（不产生钳制）。单帧跨两圈（`wrapping_sub` 只给模 2^32 小差值）本轮仍不防护，沿用 v1.0.16 口径。

**结论：唯一能把「速率撒谎」与「复位/跳变」分开的证据是「连续多帧同卡超 cap 且计数单调」。** 所以单帧即放行的方案被否——那会把复位帧的大差值放进会话累计，重开 v1.0.11 修掉、E7/E9 守着的虚高跳变。

### 改了什么

- `src/netwrap.rs`：新增 `pub const UNRELIABLE_STREAK: u32 = 3;`；`NetRow` 由四元组扩为 `(dwIndex, in, out, speed, streak)`；`net_aggregate` 返回 `(di, du, stored, unreliable)`。规则：本卡任一方向 `> cap` → `streak+1`（饱和加），两方向均未超 → 清零；`streak < 3` 超 cap 方向仍钳 0，`streak >= 3` 该卡超 cap 方向按实测放行，`unreliable = 任一卡达门槛`。`frame_cap` / `wrap_delta_u32` 签名与语义零改动；1 MiB/帧下限保留；不跨卡借额度（E9 口径不变）。
- `src/metrics.rs`：`Metrics` 新增 additive `pub net_unreliable: bool`；行表补第五元组初值 0；解包四元组并赋值。streak 只随 `prev_net` 表回存，不进 ini、不进持久化。
- `src/diagnose.rs`：新增 `assemble_diag_with_net(version, awareness, dpi, interval_ms, net_unreliable)`；`net_unreliable == false` 时逐字节等于 `assemble_diag` 四参结果，为 `true` 时在末尾追加一行 `网络速率：不可信（有网卡连续 3 帧超出链路速率上限，已按实测放行）`，仍不带尾随换行。`assemble_diag` 本体一行未改。
- `src/main.rs`：「复制诊断信息」改调新函数；`net_unreliable` 由 false 变 true 的**翻转沿**写一条 `log_config_failure("网络速率不可信：…")`，不每帧写；恢复后再越界可再写一条。
- 未新增 Win32 API、未改 `winapi.rs` / `MIB_IFROW` 布局、无新 crate 依赖、无后台线程。

### 怎么验证

三条 harness 全跑、退出码 0：
- `bash tools/netwrap_checks/run.sh` → 0（E1–E10 原有 14 条 `assert_eq!` 数值断言一条未改，仅补五元组字面量与解包）
- `bash tools/diag_checks/run.sh` → 0（A1–A8 六个 formatter 断言未动）
- `bash tools/dpi_checks/run.sh` → 0（回归）

断言计数（按**宏调用数**，不是 `grep -c` 行数）：`assert_eq!` 14 → 38、`assert!` 0 → 0（netwrap）；`assert_eq!` 15 → 20、`assert!` 30 → 35（diag）。合计 **59 → 93（+34）**。

新增覆盖五种输入：E11 正常帧（放行/streak=0/不可信 false）、E12 单卡一圈回绕（放行/streak=0）、E13 speed 撒谎单帧（钳 0/streak=1/false）、E14 连续 3 帧超 cap（前两帧钳 0、第 3 帧放行 12 MB/帧、streak=3、true）、E15 `dwSpeed == 0`（小增量走 1 MiB 兜底放行 / 大增量钳 0、streak=1）。diag 侧两组：false 逐字节等于 base（6 行 5 个 CR-LF、无尾随换行）；true 等于 base + 条件行（首行标识不变、6→7 行、6 个 CR-LF、无尾随换行）。

我另写了独立探针（不依赖 harness 断言）复跑边界：三帧后第 3、4 帧均放行 12 MB、恢复帧 streak 归 0 且不可信回落 false；单方向越界时只有越界方向放行、另一方向照常 500 B；`speed=0` 且大增量仍钳 0；快慢卡并存时不借额度。

`cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` → 退出 0，0 warning。
`cargo build --release --target x86_64-pc-windows-gnu` → 退出 0，`corrupt .drectve at end of def file` 为 mingw 基线噪声。产物 **367,104 字节**，sha256 `69c74626e0010e34663a641311e72f18c1efc90a6ae5e9d068f7274171dec2b7`（本机构建不可字节复现，同尺寸两次构建哈希不同）。

节级（虚拟大小，对 v1.0.16 资产 `objdump -h`）：`.text` `0x475f8 → 0x47778`（**+384**）、`.rdata` `0x9db0 → 0x9e70`（**+192**，新增文案与条件拼接）、`.pdata` `0x19d4 → 0x19ec`（**+24**）、`.xdata` `0x3100 → 0x3110`（**+16**）；`.idata` / `.reloc` / `.data` / `.bss` / `.CRT` / `.tls` 不变。虚拟合计 **+616**，文件 **+1,024**（差在 512 字节文件对齐）。**注意**：这是把 `Cargo.toml` 改成 1.0.17 之后重建的产物（改版本号前后字节不同，发布数字以上面这组为准）。

### 行为边界

- 前两帧超 cap 仍钳 0：复位/跳变帧不会因为这一版流进会话累计。
- 达门槛后放行的差值可能很大（例如 12 MB/帧）；这是「速率不可信，按实测计」的代价，诊断行与日志会同时留痕。
- 不可信状态按卡独立维护；单卡恢复（某帧不再超 cap）后自动回落，不粘住。
- `net_unreliable` 当前只进数据结构与剪贴板条件行，菜单灰项（五条）与 UI 文案不变。

### 本轮没验证什么

- **真机 speed 撒谎场景无法在 Linux host 复现**：驱动误报 `dwSpeed`、真实协商速率、连续超 cap 的帧分布一条都观测不到；E13/E14 的真机对应行为未验。
- **门槛 N=3 的真机合理性未验**：定时器抖动、休眠唤醒、接口 flap 下连续超 cap 的真实频率未采集，阈值可能需要真机样本后回调。
- `net_unreliable` 的界面呈现（菜单勾选、tooltip、曲线标注）未做。
- 剪贴板条件行在 Windows 真机记事本/浏览器/聊天窗里的 UTF-16 完整性与 CR-LF 呈现未验；翻转沿日志是否真的落到 `%TEMP%/perfmon_panic.log` 未验。
- 不跑 `cargo test`：crate 无 `#[cfg(test)]`，不声称单测通过。
- 64 位计数器迁移（`GetIfTable2` / `MIB_IF_ROW2`）继续顺延。
- 既有未验项延续：逐接口配对、别名去重、`dwSpeed` 读数稳定性、误钳在真实网卡上是否出现。

## v1.0.16 — 2026-12-30

> **未验证说明**：全部验证仍在 Linux host（纯函数 harness + clippy + 交叉编译）。**没有 Windows 真机**：点「复制诊断信息」之后能不能真的粘出中文、CR-LF 在记事本里是不是三行、剪贴板被别的程序占着时是不是安静地失败，都没看过。下面只保证「代码路径按 MS 文档的所有权规则写」和「拼装结果在 harness 里被断言」，不保证真机行为。

### 做了什么

诊断子菜单原来五条只能看，报问题时得手抄。这一版在子菜单末尾加一条**可点击**的「复制诊断信息」（先一条分隔线），点一下把五个字段拼成一段纯文本放进剪贴板，直接粘到 issue / 聊天窗里。

生成的文本（`\r\n` 分行，末行不带尾随换行）：

```
PerfMon v1.0.16 诊断信息
版本：1.0.16
构建：x86_64 · windows（架构/系统，非完整三元组）
DPI 感知：每显示器感知
显示器 DPI：144 DPI · 150%
刷新间隔：1000 ms
```

- 首行带版本号，粘出去能一眼认出是哪一版；字段全部复用 v1.0.15 那五个 formatter，**「不可用」项原样写「不可用」**，不补默认值。
- 行尾用 `\r\n`：`CF_UNICODETEXT` 的标准格式就是 CR-LF（MS 「Standard Clipboard Formats」页明载），旧版记事本认这个。

### 剪贴板这段为什么值得单独说

Win32 剪贴板最经典的 bug 是**重复释放**：`SetClipboardData` 成功后内存所有权移交系统，应用再 `GlobalFree` 就是双重释放。所以实现严格按一张所有权表走：

| 步骤 | 失败时 | 已分配资源 | 动作 |
|---|---|---|---|
| `OpenClipboard(hwnd)` | 返回 0 | 无 | 直接返回，不关（从未打开） |
| `EmptyClipboard()` | 返回 0 | 无 | 关闭剪贴板 |
| `GlobalAlloc(GMEM_MOVEABLE, bytes)` | NULL | 无 | 关闭剪贴板 |
| `GlobalLock(h)` | NULL | `h` | `GlobalFree(h)` + 关闭 |
| 拷贝 → `GlobalUnlock` → `SetClipboardData` | NULL | `h` | `GlobalFree(h)` + 关闭 |
| `SetClipboardData` 成功 | — | 所有权移交系统 | **绝不 `GlobalFree`、不再解引用**，只关闭 |

其他要点：
- 字节数按 `units.len() * 2`，`units = text.encode_utf16().chain(once(0))`——**UTF-16 单元数 × 2**，含结尾那个双字节 0。
- `OpenClipboard` 传本窗 `hwnd`，**不传 NULL**（NULL owner 会让 `EmptyClipboard` 把 owner 置于 NULL，随后 `SetClipboardData` 失败）。
- 顺序固定 Lock → 拷贝 → **Unlock** → `SetClipboardData` → `CloseClipboard`；Unlock 必须在设置数据之前。
- `OpenClipboard` **单次尝试，不重试、不 `Sleep`**：剪贴板被占是常态，在 UI 线程里等会卡菜单。失败只写一条 `%TEMP%\perfmon_panic.log`（复用既有 `log_config_failure`），不弹框打断。
- 不涉及 `OpenProcess` / `CloseHandle`；`GlobalFree` 全文件只在两条失败分支出现。

### 纯函数与 harness

- `src/diagnose.rs` 新增 `assemble_diag(version, awareness, dpi, interval_ms) -> String`：吃原始值吐文本，不碰 FFI、不读时钟、不读命令行。构建行仍由 `format_target()` 出。
- `tools/diag_checks/` 增 A1–A8：全可用 / 全部不可用（版本空串 + 感知 None + DPI None）/ 未感知 96DPI / 混合（系统感知 + DPI 不可用）/ 六行结构与 `\r\n` / 结尾无多余空白 / 未知枚举 / 首行版本串回显。**未删既有断言：`assert!` / `assert_eq!` 宏调用合计 19 → 45（+26）**；A1–A8 每条用例内部是多条宏，不是一条用例一个宏。

### 验证（本轮实跑）

- `bash tools/diag_checks/run.sh` → 退出码 **0**，末行 `ALL DIAG CHECKS PASSED`；A7 打印的整段文本（含「DPI 感知：未知」「显示器 DPI：不可用」）已粘在回执里。
- `bash tools/dpi_checks/run.sh` → 退出码 **0**；`bash tools/netwrap_checks/run.sh` → 退出码 **0**（E1–E10 回归未破）。
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` → 退出码 **0**，0 warning。
- `cargo build --release --target x86_64-pc-windows-gnu` → 退出码 **0**。产物 **366,080 字节**（v1.0.15 为 363,520，**+2,560**），sha256 `7d9f663b272ab9e5467aa99b373a72e9349e6a77ba7bdbd3e3ec6d89a6db02ce`。
  - 节级对比（拿 v1.0.15 Release 资产 objdump，按虚拟大小）：`.text` `0x46d68 → 0x475f8`（**+2,192**）、`.rdata` `0x9b30 → 0x9db0`（**+640**，新增菜单项文案与拼装字符串）、`.idata` `0x1c08 → 0x1d2c`（**+292**，多出 8 个导入符号）、`.pdata` `0x1968 → 0x19d4`（**+108**，异常展开表）、`.xdata` `0x309c → 0x3100`（**+100**）、`.reloc` `0x358 → 0x35c`（**+4**）；`.data` / `.bss` / `.CRT` / `.tls` 不变。虚拟大小合计 +3,336，而文件只 +2,560 —— 差在 512 字节文件对齐与虚拟/原始大小不一致，两者不是同一个量。
- `corrupt .drectve at end of def file` 为 mingw 基线链接器噪声；本机构建不可字节复现，哈希仅本次记录。
- crate 内无 `#[cfg(test)]`，**未跑 `cargo test`，不声称单测通过**。
- `git diff --numstat`：`src/main.rs` 63+/0、`src/diagnose.rs` 21+/0、`src/winapi.rs` 12+/0、`tools/diag_checks/diag_checks.rs` 66+/1−、`tools/diag_checks/README.md` 2+/1−；`Cargo.toml` / `Cargo.lock` 各 1+/1−。

### 行为变化边界

- **不变**：采样、聚合、定时器、绘制、`present()`/分层窗口、DPI 感知与实际缩放、ini 键名与解析、注册表、拖拽与多屏定位（仍冻结）。五个灰项一个字符都没动。
- **新增**：子菜单里多一条分隔线 + 一条可点项；点击时执行一次剪贴板写入。**成功没有任何界面反馈**——不弹框、不改状态栏，粘出来才知道成没成；这是有意的（不想为一次复制打断悬浮窗），但也确实是个体验缺口。

### 发布后订正（REVIEW16）

tag `v1.0.16` 已推不改，以下三处以新 commit 更正，Release 正文同步：

1. **断言数写错**：原写「19 → 30（+11）」，那是按 `grep -c assert` 的行数算的，混了 `assert!` 与 `assert_eq!`。实际宏调用 **19 → 45（+26）**（`assert!` 6→30、`assert_eq!` 13→15）。
2. **节级对比不全**：原只列 `.text`/`.rdata`/`.xdata`，漏了 `.idata`（+292，8 条导入符号）、`.pdata`（+108）、`.reloc`（+4）。
3. **中间构建哈希不宜进交付文档**：原稿还写了一个「改版本号前」那次构建的字节数与哈希，那个产物没有发布、远端无从核对，留着只会让人以为有两个资产。已删去那组数字，只保留「改版本号前后字节不同，发布以最终构建为准」这句结论。

### 本轮没验证什么

- 真机粘贴效果：中文与 `·`、`：` 的 UTF-16 完整性，CR-LF 在旧版记事本 / 浏览器输入框 / 聊天窗里的分行表现。
- `OpenClipboard` 被占用时返回 0 的真实行为，以及失败是否确实只落到日志文件。
- 子菜单里「五条灰项 + 分隔线 + 一条可点项」的真机渲染与点击命中区（灰项与可点项在同一个子菜单里混排，没在真机上看过）。
- 成功后系统侧内存生命周期（无法重复释放、无悬挂指针）——按文档写的路径，堆行为没验。
- 点击瞬间这四次 user32 + 四次 kernel32 调用的耗时未测，不声称「零开销」，也没加缓存。

## v1.0.15 — 2026-12-29

> **未验证说明**：本轮验证全在 Linux host（纯函数 harness + clippy + 交叉编译）。**没有在 Windows 真机验证**：菜单里那个「诊断信息」子菜单能否正常展开、五条灰项的文本宽度是否被系统菜单裁掉、`GetProcessDpiAwareness` 与 `GetDpiForWindow` 在这台机器上的真实返回值，全部没看过。下面每个字段只保证「值取自运行时或编译期常量」，不保证「值在真机上长这样」。

### 做了什么

菜单里新增一个**只读的灰色子菜单「诊断信息」**，挂在「关于 / 操作说明」之后。这个工具以前出问题只能靠猜，现在关键运行事实能直接看见。

五条灰项（`MF_GRAYED`，不可点）：
1. **版本**：`env!("CARGO_PKG_VERSION")`，编译期常量，不是写死的字符串。
2. **构建**：`std::env::consts::{ARCH, OS}` 拼的「架构 · 系统」，**文案里明确标注「非完整三元组」**。
3. **DPI 感知**：动态解析 `shcore.dll` 的 `GetProcessDpiAwareness(GetCurrentProcess(), &v)`：0 未感知 / 1 系统感知 / 2 每显示器感知 / 其他或查询失败 → 未知或不可用。
4. **显示器 DPI**：动态解析 `GetDpiForWindow(hwnd)`，套既有 `dpi::dpi_scale` 折算百分比，显示如 `144 DPI · 150%`；拿不到或为 0 显示「不可用」。
5. **刷新间隔**：当前 `interval_ms` 的值。

### 三个字段为什么没做成"看起来很全"的样子

- **没有完整构建三元组**：Cargo 的 `TARGET` 环境变量**只注入给 build script**，源码里 `env!("TARGET")` 拿不到。本仓没有 `build.rs`，为了一行展示去加 build script 属于扩大构建面，本轮不做——所以退成架构/系统，并在文案里明说「非完整三元组」。
- **没有显示间隔的"来源"**：源码里 `ViewOptions` 没有来源字段，间隔只可能来自 ini 合法值或默认 1000（`main.rs:246-274`；全仓无命令行解析）。要显示来源就得改配置加载链路并新增状态，本轮不碰，所以**只显示值、不显示来源**。
- **DPI 感知不写 "Per-Monitor V2"**：枚举 2 在 API 层无法区分 V1 / V2，写 V2 就是编。文案只写「每显示器感知」。

### 改了什么

1. **新增 `src/diagnose.rs`（50 行）**：纯格式化函数，不依赖任何 Windows / FFI 类型，host 可直测。
   - `format_version(v: &str) -> String`：空串 → 「不可用」。**版本串由调用方传入**（`env!` 留在 `main.rs`），这样 harness 不必依赖 Cargo 注入。
   - `format_awareness(Option<u32>) -> &'static str`：`None` → 不可用；0/1/2 → 未感知 / 系统感知 / 每显示器感知；其他 → 未知。
   - `format_dpi(Option<u32>) -> String`：`None`/0 → 不可用；否则 `{dpi} DPI · {pct}%`（`dpi_scale(dpi)*100` 四舍五入）。
   - `format_interval(ms)`、`format_target()`。
2. **`src/main.rs`（72+/0− 纯新增）**：`mod diagnose`；`show_menu` 里构造子菜单（挂在 `ID_ABOUT` 之后）；两个只读查询函数 `process_dpi_awareness()` / `window_dpi(hwnd)`，沿用既有 `LoadLibraryW` + `GetProcAddress` + `transmute_copy` 动态解析风格，**失败一律 `None` 而不是猜默认值**。
   - 灰项用独立 id（119–123），**不复用** `ID_CONFIG_FAIL`：Windows 允许同菜单内重复 id，但按 id 反查只会命中第一项，留歧义没意义。`apply_menu` 未加分支（灰项不可点）。
   - 子菜单由末尾唯一的 `DestroyMenu(menu)` 连带销毁，无重复销毁。
   - 句柄用 `GetCurrentProcess()` 伪句柄：不 `OpenProcess`、不 `CloseHandle`、不涉及权限。
3. **新增 `tools/diag_checks/`（`diag_checks.rs` 64 行 / `run.sh` 20 行 / `README.md` 26 行）**：`include!` 真实 `src/diagnose.rs` 与 `src/dpi.rs`，12 条断言覆盖每条分支，含「不可用」「未知」分支与 host 架构断言（只验格式、不绑死具体架构串）。

### 验证（本轮实跑）

- `bash tools/diag_checks/run.sh` → 退出码 **0**，末行 `ALL DIAG CHECKS PASSED`。**19 条断言**逐条输出：`format_version("1.0.15")` / `format_version("")` → 不可用；awareness None/0/1/2/3；dpi None/0/96/144；interval 500/1000/2000/5000；target 格式。
- `bash tools/dpi_checks/run.sh` → 退出码 **0**（8 档 + R1–R11 回归未破）。
- `bash tools/netwrap_checks/run.sh` → 退出码 **0**（E1–E10 回归未破）。
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` → 退出码 **0**，0 warning。
- `cargo build --release --target x86_64-pc-windows-gnu` → 退出码 **0**。产物 **363,520 字节**（比 v1.0.14 的 361,472 多 **2,048**），sha256 `767fd6de913432a555cf090a7a6507d923f4a02babcb12f53e7203cf06a5bbb8`。
  - 节级（拿 v1.0.14 Release 资产对比）：`.text` `0x46748 → 0x46d68`（**+1,568**）、`.rdata` `0x99d0 → 0x9b30`（**+352**，新增的中文文案与格式化字符串落在这里）、`.data` / `.xdata` 不变。合计 +1,920，加上对齐到 2,048——增量与新代码方向一致。
- `corrupt .drectve at end of def file` 为 mingw 基线链接器噪声；本机构建不可字节复现，哈希仅记录。
- crate 内无 `#[cfg(test)]`，**未跑 `cargo test`，不声称单测通过**。
- `git diff --numstat`：`src/main.rs` **80+/0**（原稿写 72+/0 少算了后来补的 5 个 `ID_DIAG_*` 常量与注释共 8 行）；新建 `src/diagnose.rs`（50 行）、`tools/diag_checks/*`（64+20+26 行）；`Cargo.toml` 1/1、`Cargo.lock` 1/1。

### 订正（发布后自查）

tag `v1.0.15` 里的 CHANGELOG 有两处数字写小了：`src/main.rs` 实际 **80+/0**（不是 72+/0）、diag harness 实际 **19 条断言**（不是 12 条）。另有一处注释残留说「灰项 id 复用 ID_CONFIG_FAIL」，而代码早已改成 119–123 独立常量。三处都**不改 tag**，走后续订正 commit：注释与本文数字在本 commit 更正，Release 正文同步更正。

### 行为变化边界

- **不变**：采样、聚合、定时器、绘制、`present()`/分层窗口、DPI 感知设置与实际缩放行为、ini 键名与解析、注册表、拖拽（仍冻结）、多屏定位（仍冻结）。
- **新增**：右键菜单多一个「诊断信息」子菜单；菜单展开时多两次只读 API 调用（`GetProcessDpiAwareness`、`GetDpiForWindow`）。

### 本轮没验证什么

- **真机菜单渲染**：子菜单能否正常弹出、五条灰项的文本是否被系统菜单宽度裁掉、灰项的灰色状态是否直观，全未看。
- **两个 API 的真实返回值**：`GetProcessDpiAwareness` 在本程序（Per-Monitor V2 已设置）下是否返回 2、`GetDpiForWindow` 返回的 DPI 值，未在 Windows 上读。
- 低版本回退路径（shcore 缺失 / 函数不存在 / HRESULT 非 S_OK）的真机表现未验。
- **菜单展开瞬间这两次调用的耗时未测**——没有声称"零开销"，也没有加缓存。
- 架构/系统不是构建三元组这一点已在界面文案里标注，不是缺陷。

## v1.0.14 — 2026-12-28

> **未验证说明**：本轮所有验证都在 Linux host 完成（harness + clippy + 交叉编译）。**没有在 Windows 真机多屏高 DPI 环境验证**：`WM_DPICHANGED` 是否真的在跨屏拖动时投递、`lParam` 建议矩形的实际取值、采纳位置后分层窗口与内容的贴合度、`x/y` 回写后的 ini 恢复与拖拽偏移，全部没在真机看过。策略选择（只采纳位置、不采纳建议尺寸）也是按代码推理定的，没有真机对比。

### 先纠一个前提（你给的方向里有一处不成立）

这轮的需求描述是「从 `lParam` 解析 `RECT`：`LOWORD(lParam)` 是 left、`HIWORD(lParam)` 是 top，right/bottom 分别在高 16 位，拆的时候要用有符号 16 位扩展」。**这条对 `WM_DPICHANGED` 不成立**：

- 微软文档对 `WM_DPICHANGED` 的 `lParam` 定义是 **pointer to a `RECT` structure**，官方示例就是 `RECT* const prcNewWindow = (RECT*)lParam;`（https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged）。
- `RECT`（`winapi.rs:170-175`）四个字段都是 `LONG`（i32），**没有 16 位打包**，因此也不存在「坐标跨 ±32767 只能近似」这个限制——那是打包型矩形才会有的问题，本消息不涉及。
- 所以实现里没有 `as i16 as i32` 扩展：按 i32 原样读。

真正成立的前提是 `wParam`：低 16 位是新 X DPI、高 16 位是新 Y DPI（v1.0.13 已经在取 `w & 0xFFFF`）。

### 改了什么

1. **新增纯函数 `src/dpi.rs::suggested_rect(left, top, right, bottom) -> Option<(x, y, w, h)>`**：把建议矩形折算成 `SetWindowPos` 要的 x/y/w/h；宽或高 ≤ 0 返回 `None`（退化矩形，调用方保持现有几何不动）。宽高用 `checked_sub` 计算：i32 极值组合下普通减法在 `overflow-checks=false` 的 release 构建里会回绕，虽然回绕值必为负、仍会被 `w <= 0` 拦住，但语义上应当显式判溢出。
2. **`WM_DPICHANGED` 采纳系统建议位置**（`src/main.rs:530-553`）：保留 v1.0.13 的 scale 纠偏，之后读 `lParam` 指向的 `RECT`（**先判空指针**），过 `suggested_rect`，`Some` 时调既有 `move_to(x, y)` 摆位——`move_to` 内部已经是 `SetWindowPos(..., SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)`，同时回写 `App.x/App.y`，所以退出时的 ini 落盘与后续拖拽偏移拿到的都是新坐标，不会读到旧值。
3. **`tools/dpi_checks/` 扩 R1–R11 十一条断言**：常规矩形、负坐标、宽 0、高 0、right<left、bottom<top、极端 i32 负值、越过 32767 的坐标、以及宽/高方向的 i32 极值溢出（R10/R11 → `None`）。既有 8 档 `dpi_scale` 断言一行未动。

**只采纳位置、不采纳建议宽高**，理由：本仓窗口高度是动态 `used_h`（内容多高画多高，`ui.rs:850/:917-927`），系统建议高度按它自己的尺寸模型给，直接套可能裁掉底部内容或留空条；宽度 `self.w` 已按新 scale 重算（`ui.rs:189`）。这条是**有意的取舍**，不是漏做。

### 与 `correct_render_dpi()` 会不会打架

不会，时序上不重叠（读码确认，非假设）：`correct_render_dpi` 在 `CreateWindowExW` 之后、消息循环之前只跑一次（调用点 `main.rs:722`），函数体内**不做任何 SetWindowPos**；`WM_DPICHANGED` 只可能在消息循环（`:754-762`）内触发。裁决规则：启动期以 `correct_render_dpi` 为准，运行期 DPI 变化以 `WM_DPICHANGED` 分支为准，后者不回写启动期路径。

### 行为变化边界

- **不变**：单显示器且 DPI 未变的日常帧；启动期位置；`present()` 的 `SWP_NOMOVE` 尺寸策略（`ui.rs:917-927` 未动）；菜单、托盘、会话累计、网络差值口径；拖拽逻辑（`main.rs:460-494` 仍冻结）。
- **变了**：窗口跨到不同缩放显示器、或所在显示器 DPI 被系统调整时，窗口按系统建议的左上位置摆位（v1.0.13 是不读 `lParam`、保持原像素坐标）。

### 验证（均为本轮实跑）

- `bash tools/dpi_checks/run.sh` → 退出码 **0**，`ALL DPI CHECKS PASSED`（8 档 `dpi_scale` + R1–R11）。
- `bash tools/netwrap_checks/run.sh` → 退出码 **0**，`ALL NETWRAP CHECKS PASSED`（E1–E10 回归未破）。
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` → 退出码 **0**，0 warning。
- `cargo build --release --target x86_64-pc-windows-gnu` → 退出码 **0**。产物 **361,472 字节**，sha256 `417618d70f599d5dbb6e178d392caa02cddc4a2ae4624c2ada429166e66173ed`。
  - 哈希说明：本机构建不可字节复现，同一份源码每次重编 sha256 都不同（PE 头 `TimeDateStamp`/`CheckSum` 差异）。本轮先后出现过 `1c355457…`、`de956419…`、`417618d7…`；**发布资产已替换为最终构建，远端下载校验以 `417618d7…` 为准**。`v1.0.14` tag 所在提交（`44749fe`）里的本行写的是当时的 `1c355457…`，随后由 `38d33b6`/本轮提交订正——tag 不重打，按「tag 推出不改、订正走新 commit」处理。
  - **注意体积与 v1.0.13 相同（都是 361,472）**。节级核对（拿 v1.0.13 Release 资产对比，`objdump -h`）：`.text` `0x46708 → 0x46748`（**+64 字节**）、`.xdata` `0x3098 → 0x309c`（**+4 字节**），合计 +68 字节；文件级 512 对齐把增量吸收，所以文件大小不变、内容不同（sha256 与 v1.0.13 的 `1455a032…` 不同）。这一点是核过的，不是猜的。
- `corrupt .drectve at end of def file` 仍为 mingw 基线链接器噪声，非本轮引入；本机构建不可字节复现，哈希仅记录。
- crate 内无 `#[cfg(test)]`，**未跑 `cargo test`，不声称单测通过**。
- `git diff --numstat`（发布提交实测）：`src/dpi.rs` 17+/0、`src/main.rs` 10+/1、`tools/dpi_checks/dpi_checks.rs` 51+/0、`Cargo.toml` 1/1、`Cargo.lock` 1/1。

### 本轮没验证什么 / 没做什么

- **真机零验证**：消息投递、建议矩形实值、跨屏采纳、分层窗口贴合、`x/y` 回写后的拖拽与 ini 恢复，全部未在 Windows 上跑过。**「多屏 / 高 DPI 已适配」这句话本版不成立。**
- 建议矩形的宽高未采纳，因此「系统建议尺寸是否更适合本仓」未评估。
- 多屏手动定位（D5 其余部分）与拖拽跟手仍冻结。
- `dwSpeed` 误钳的降级处理（本轮备选 B）未做：放开 1 MiB 下限会重开 E9 守着的虚高跳变路径，且网络卡异常没有现成诊断出口，判断为风险大于收益。

## v1.0.13 — 2026-12-27

> **先纠一个前提**：这个仓库**不是「没有 DPI 感知、高分屏被系统位图拉伸」的状态。** `enable_dpi_awareness()`（`main.rs:582`）自 v1.0.0 起就在运行：优先动态解析 `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`，拿不到再回退 `SetProcessDPIAware`；UI 几何也一直按 `scale` 缩放（`ui.rs:189/190` 的 `360.0*scale` / `1000.0*scale`，`px(v)` 全部乘 scale）。真正的缺口在**逐显示器**这一层。

### 修复
- **`WM_DPICHANGED` 改用消息自带的新 DPI，不再回头读主显示器。** 原实现（`main.rs:529-540`）在这个分支里调 `system_scale()`，而 `system_scale()` 取的是 `GetDC(NULL)` + `GetDeviceCaps(LOGPIXELSX)`，那是**主显示器 / 系统 DPI**。Per-Monitor V2 下窗口被拖到另一台不同缩放的显示器时，该消息的 `wParam` 低 16 位才是新 DPI，原实现会算错（同缩放的显示器之间拖动察觉不到，混合缩放才暴露）。现在取 `(w & 0xFFFF)`；为 0 时回退 `system_scale()`。
- **`lParam` 仍然不读。** 它是系统建议的新窗口矩形，改它就是改多屏定位/拖拽（冻结项）。所以本版**不会**在换屏时按系统建议重新摆位，只纠正渲染缩放 —— 这一点是明确的取舍，不是遗漏。
- **启动时按窗口所在显示器纠偏一次。** 新增 `correct_render_dpi()`（`main.rs:604-628`）：`CreateWindowExW` 成功后、首次 `redraw()` 前，动态解析 `GetDpiForWindow`（user32，Win10 1607+，`GetProcAddress` 拿，拿不到就跳过）读窗口真实 DPI，与当前 `render.scale` 差 > 0.01 才重建。覆盖的场景是「配置文件把窗口恢复到另一台不同缩放的显示器」——启动时 `system_scale()` 读的是主显示器，这种情况下会偏。
- **新增纯函数 `src/dpi.rs`**：`dpi_scale(dpi: u32) -> f32 = clamp(dpi/96, 0.75, 3.0)`，与 `system_scale()` 的夹取口径一致。`dpi == 0` 表示未知，调用方回退，函数本身返回下限 0.75（文档注释里写死这点，避免被当有效值用）。

### 行为变化边界
- **单显示器、不改缩放：预期无变化。** 依据是代码推演——同一显示器上 `GetDpiForWindow` 与 `system_scale()`（`GetDpiForDesktop`/`GetDeviceCaps` 路径）应返回同一 DPI，差值 ≤ 0.01 时不重建。**这条是推演，不是真机观测**；两个 API 在 125%/150% 这类非整数缩放下是否严格同值，未在 Windows 上核过。
- **改缩放 / 跨不同缩放显示器拖动：** 渲染缩放改用新显示器 DPI（原来会用主显示器 DPI，可能差一档）。窗口宽度随 `Render::new(scale)` 的 `360*scale` 重建，`present()` 的 `last_h` 从 0 起算，会 `SetWindowPos(..., self.w, used_h, SWP_NOMOVE)` 把宽度调整到新值；**左上角位置不动**。
- **老系统（Win7/8）：** `GetDpiForWindow` 与 `SetProcessDpiAwarenessContext` 都经 `GetProcAddress` 动态解析，拿不到就走 `SetProcessDPIAware` / 跳过纠偏，不存在加载期 unresolved symbol。本仓没有新增任何静态 `#[link]` 声明。
- **固定像素的只有 1 px 网格线与部分描边**：它们不乘 scale，高 DPI 下仍是 1 物理像素（视觉上偏细）；其余小条宽/内边距走 `px()` 会随 scale 变。初始定位边距 `default_position()` 的 `-12 / +12` 也是固定像素。这是本轮**已知且未改**的细节。

### 验证
- `bash tools/dpi_checks/run.sh` → 退出码 **0**，`ALL DPI CHECKS PASSED`；断言：`96→1.0`、`120→1.25`、`144→1.5`、`192→2.0`、`288→3.0`、`72→0.75`（下限）、`960→3.0`（上限）、`0→0.75`（未知哨兵）。
- `bash tools/netwrap_checks/run.sh` → 退出码 **0**，E1–E10 未受影响。
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` → 退出码 **0**，warning **0**（过程中修掉一条 `unused_unsafe`）。
- `cargo build --release --target x86_64-pc-windows-gnu` → 退出码 **0**。产物 **361,472 字节**（比 v1.0.12 的 360,960 多 512 字节，本轮确有新代码），sha256 `1455a032dd95dd7fb76de8ed98410c11d6cc1a0d9ebf04c3cce2d8fe619e514d`。`corrupt .drectve at end of def file` 仍为 mingw 基线噪声。本机构建不可字节复现，哈希仅记录。
- `git diff --numstat`（发布提交实测）：`src/main.rs` 38+/1−、`src/dpi.rs` 10+/0、`tools/dpi_checks/README.md` 19+/0、`dpi_checks.rs` 39+/0、`run.sh` 20+/0、`Cargo.toml` 1/1、`Cargo.lock` 1/1、`CHANGELOG.md` 31+/1−（1 行删除是本轮新增段内的同一行改写）、`README.md` 2/2（体积串同步 361,472 字节）。

### 没做什么 / 没验证什么
- **Windows 真机零验证**：`WM_DPICHANGED` 是否真的投递、跨屏拖动后新 DPI 是否被正确采纳、`GetDpiForWindow` 在 Win10 1607 以下是否按预期跳过、重建后窗口尺寸与绘制是否正常 —— 全部未观察。**所以「高分屏已适配」这句话本版不成立，只能说「缩放来源从主显示器改成了窗口所在显示器」。**
- 拖到不同缩放显示器时窗口**不会**按系统建议矩形重新摆位（`lParam` 有意忽略），跨屏后可能出现部分越界，属冻结项内的已知取舍。
- `correct_render_dpi`、`WM_DPICHANGED` 分支、动态解析链路都不在 harness 覆盖内（harness 只证 `dpi_scale` 算术）。
- crate 无 `#[cfg(test)]` 单测可执行，未跑 `cargo test`，不声称单测通过。
- 未验证 `GetDpiForWindow` 返回 X/Y 不一致时只取低 16 位（X）是否够用。

## v1.0.12 — 2026-12-26

> **本版 `src/` 0 行改动。** 这是一次「结案 + 测试资产入库」的补丁版：N4 剩下的三条候选全部给出裁定（两条不改、一条需真机前置），并把此前躺在未跟踪 `plans/` 里的纯函数 harness 搬进仓库跟踪树、补两条新断言。功能行为与 v1.0.11 等价。

### 裁定：N4 剩余三条

- **单帧跨两圈——不做，按不可判定结案。** `netwrap.rs:21` 的 `wrapping_sub` 只给出模 2^32 的余数；同一个 `(cur, prev)` 背后可能是「一次环绕」「两次环绕」「计数器复位」三种互斥真值，真值圈数 `k` 不在单帧读数里。加强 dt 物理上限比较、加第二阈值分级，都不产生新的观测量，只会把现在放的放成钳、把现在钳的放成放，且无法在纯函数层证明哪边对。**这不是「暂时没做」而是「单帧读数不足以判定」**：缺的是信息，不是测试手段。
- **`cur ≥ prev` 异常大跳变——已闭合，不重复实现。** 逐行核：`netwrap.rs:21-22` 的 `wrapping_sub` 在 `cur ≥ prev` 时就是普通减法，`d > cap` 一律钳 0；`:38` 的 cap 是逐卡的，入向出向共用同一条。harness E4（增量 4,294,966,295 钳 0）、E7/E9（慢卡 200 MB / 150 MB 钳 0，快卡正常增量放行）实跑通过。不存在「`cur ≥ prev` 但超本卡上限仍被放行」的出口。
- **`dwSpeed` 失真导致误钳——本轮不落地，缺真机前置。** 现状兜底是每帧 1 MiB 下限（dt=1s 时 ≈ 8.39 Mbps）：一张真实 100 Mbps 的卡若把速率误报成 5 Mbps，正常一帧 12,500,000 字节是下限的 11.92 倍，仍会被钳 0。可行的补救方向是「误报低速时 fallback 到全局最快链路 cap」，但它**会把 v1.0.11 修掉的借用缺陷部分带回来**：

  | 误报卡一帧增量 | 现状（逐卡 cap） | fallback 到全局最快 cap（1 Gbps 邻居） |
  | --- | --- | --- |
  | 12,500,000（真实 100 Mbps 流） | 0（误钳） | 12,500,000（放行，目标达成） |
  | 150,000,000（异常跳变） | 0（钳制） | 150,000,000 ≤ 156,250,000 → **放行（借用）** |

  而且判定「一张卡是真慢还是误报」需要阈值 S，S 取低兜不住 5 Mbps 量级误报、取高会把真 10 Mbps 链路误判成误报；驱动是否误报、误报分布、真实协商速率，在 Linux host 上一条都观测不到。**没有真机样本之前，这个改动是拿一个已披露的误钳换一个已修复的虚高，不做。**

### 新增：纯函数 harness 入库

- 新增 `tools/netwrap_checks/`：`netwrap_checks.rs`（`include!("../../src/netwrap.rs")` 引真实源码，不复制实现）、`run.sh`（一键编译+运行，退出码写 `.exit` 不被管道吞）、`README.md`（说明为何不能进 `cargo test`：crate 只对 Windows target 编译，`src/winapi.rs` 的 extern 链接系统库，host Linux 上 cargo 编不过）。
- **E1–E8** 从 `plans/harness/plan11_n4_wrap.rs` 迁入，语义不变。
- **新增 E9**：一帧内 100 Mbps 卡 A + 2.5 Gbps 卡 B，A 的 cap = 15,625,000、B 的 cap = 390,625,000；给 A 喂 150,000,000 字节（超 A 上限、低于 B 上限）→ 钳 0，B 的 100,000,000 正常增量照常计入，聚合 `di = 100,000,000`。这条把「慢卡不借快卡额度」钉成回归断言。
- **新增 E10**：`frame_cap(0, 1000) == 0`，确认纯函数本身不含下限；聚合侧 1 MiB 下限的兜底由 E8 覆盖，不重复造断言。

### 验证

- `bash tools/netwrap_checks/run.sh` → 退出码 **0**，末尾 `ALL NETWRAP CHECKS PASSED`，E1–E10 逐条打印。
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` → 退出码 **0**，warning **0**。
- `cargo build --release --target x86_64-pc-windows-gnu` → 退出码 **0**。
- 交叉编译产物（`perfmon.exe`，发布资产名 `PerfMon.exe`）：360,960 字节，sha256 `dde27d534dc09bd2667d97e030176978896c2804d167730babbebbf333b8de86`（x86_64-pc-windows-gnu，release）。**本轮 `src/` 未改，产物与 v1.0.11 功能等价**（严格说：相对 `v1.0.11` 这个 tag，`src/` 仅差 `metrics.rs` 一行注释——v1.0.11 发布后 `a60c3cc` 的注释订正；注释不进产物，`src/` 相对 v1.0.11 之后的最新 main `a60c3cc` 才是 0 改动）；体积相同、字节不同（PE 头 `TimeDateStamp` / `CheckSum` 差异），本机构建不可字节复现，哈希仅作记录、不用于跨版本相等性比对。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。
- `git diff --numstat`：`Cargo.toml` 1/1、`CHANGELOG.md` 新增、`tools/` 三个新文件；`src/` 0/0。

### 本轮没做什么 / 没验证什么

- Windows 真机未运行验证：逐卡上限的实际拦截效果、`dwSpeed` 协商速率与误报情况、`MIB_IF_ROW2` 布局与 `InterfaceIndex` 跳变（`GetIfTable2` 迁移按「host 不可验证」继续搁置，不再回头）。
- `tools/netwrap_checks/*.rs` 不在 cargo target 内，不经 `cargo clippy`；其类型正确性只由 `run.sh` 的 `rustc -O` 编译通过佐证。
- crate 内没有 `#[cfg(test)]` 单测（crate 只对 Windows target 编译），本轮未跑 `cargo test`，不声称单测通过。
- `metrics.rs` 采样块接线、跨帧逐接口配对、别名去重属 host 不可执行范围，harness 覆盖不到。

## v1.0.11 — 2026-12-25

### 修复 / 加固
- **P11-B2 网络逐卡上限：cap 从「最快网卡全局基准」收紧到「本卡链路速率」**：v1.0.10 的合理性上限按本机最大链路速率折算（帧字节 × 1.25，下限 1 MiB）。当本机最快链路明显快于某张慢卡时，那张卡的不可能跳变会落进快卡撑出来的宽松上限里被放行。现在行表带本卡 `dwSpeed`，聚合时逐卡经 `frame_cap(链路速率, dt)` 算本行上限再各自钳制；`NetRow` 增加第四元素 `speed_bps`，会话累计仍复用同一增量，口径不变。（`src/netwrap.rs`、`src/metrics.rs`）
- **`wrap_delta_u32` 判定口径注释显式化**：`cur ≥ prev` 为普通增量、`cur < prev` 按一次 2^32 环绕折算，折算值超 cap 判复位或跨两圈异常钳 0；函数体数值与上一版一致。注释明写单帧跨两圈不可检测（`wrapping_sub` 只给模 2^32 小差值，一圈/两圈无法从单帧读数区分），该边界本轮不防护。（`src/netwrap.rs`）

### 行为变化边界（如实记录）
- **正常帧数值不变**：`cur ≥ prev` 且增量未超本卡上限时，差值与会话累计与旧实现一致。
- **单网卡机器完全不变**：一台机器只有一张在采样的网卡时，旧全局上限就等于本卡上限，行为一字不差。
- **只有多网卡、且最快链路明显快于该卡时才有区别**。判据：旧版钳 0 的门槛是「增量 > 最快链路 × dt/8 × 1.25（下限 1 MiB）」。dt=1s 时，最快链路 1 Gbps 对应 156,250,000 字节/帧——100 Mbps 卡一帧报 200 MB 这种跳变，**旧版其实也会钳 0**；只有最快链路约 1.28 Gbps 以上（2.5G / 10G 网口），旧版才会把它当合法流量放行。改后一律按本卡上限（100 Mbps → 15,625,000 字节/帧 @dt=1s）钳 0。
- **快卡不受牵连**：同一帧里 1 Gbps 卡 100,000,000 字节的增量仍低于它自己的 156,250,000，照常放行。
- **已知误钳风险**：若某驱动把 `dwSpeed` 报得远小于真实速率，该卡正常流量会被误钳 0；1 MiB/帧 下限（≈8.4 Mbps @ dt=1s）只兜住链路速率读成 0 或误报极小的慢链路，兜不住「报错速率的快链路」。

### 结构
- 新增纯函数 `frame_cap(speed_bps, dt_ms)`：链路速率 × dt/8 × 1.25 余量，不含下限；1 MiB 下限在 `net_aggregate` 调用侧兜底。`net_aggregate` 第三参数由全局 `cap` 改为 `dt_ms`，逐卡算上限。
- 未动：ini 字段名与解析口径、注册表 Run 键路径与键名、`#[repr(C)]` FFI 布局、`GpuInfo` / `Metrics` 字段名与类型、`src/winapi.rs`、`src/ui.rs` 渲染。

### 构建产物
- 交叉编译产物（`perfmon.exe`，发布资产名 `PerfMon.exe`）：360,960 字节，sha256 `1e6c696b8f882998b0cbab1f75264f16a164dcdd3bf4cc3893796bf8688e3759`（x86_64-pc-windows-gnu，release）。体积与 v1.0.10 相同（360,960 字节）——这是观察到的结果；我没有做反汇编级比对去确认「代码增量被对齐填充吸收」这个解释，只核过节表偏移未变。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。本机构建不可字节复现（PE 头 `TimeDateStamp` / `CheckSum` 会差几字节），哈希仅作记录，不用于跨版本相等性比对。

### 测试
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings`：退出码 0、0 告警。
- Linux harness（`plans/harness/plan11_n4_wrap.rs`，用 `include!` 引入真实的 `src/netwrap.rs`，`rustc --edition 2021 -O` 编译）：编译退出码 0、运行退出码 0，输出 `E5 two-wrap unknown boundary: delta=400 (expected 400, not protected)` 与 `ALL PLAN11 N4 CHECKS PASSED`。断言实跑数字：E1 正常增量 10,000；E2 跨 2^32 得 1,296；E3 复位折算超 cap 钳 0；E4 `cur ≥ prev` 大跳变钳 0；E5 两圈边界 400（仅记录不防护）；E6 聚合 11,296 / 3,000；E7 快卡放行 100,000,000、慢卡钳 0；E8 速率读 0 卡 10,000 字节增量受下限兜底。
- 二进制字面量核对本轮不适用：本次改动没有新增用户可见字符串，crate 未引用 `CARGO_PKG_VERSION`，不做「字面量命中」验收。
- crate 内 `#[cfg(test)]` 单测在本机跑不了（PE 不可运行、host Linux 缺 Windows 导入库，基线同现），本轮未跑 `cargo test`，不声称单测通过。

### 本轮没做什么 / 没验证什么
- 没做：`GetIfTable2` + `MIB_IF_ROW2` 换 64 位计数器 API（1352 字节手写 FFI 布局 host 不可执行验证、别名 Luid 身份未查清，顺延到带真机检查点的专门补丁）；单帧跨两圈防护；cap 斜率判定 / 计数器复位持久化标记；高 DPI / 多屏 / 拖拽（D5）；`menu_notes`。
- 没验证：**Windows 真机零运行**——逐接口配对、miniport 别名去重、`dwSpeed` 读数稳定性、逐卡上限在真实链路波动下是否过严过宽、误钳风险是否在真实网卡上出现，均未在真机观察。harness 只覆盖纯函数，行表带速率与 prev 落库时机的接线层 host 不可执行。

## v1.0.10 — 2026-12-24

### 修复 / 加固
- **P10-B 网络累计计数器回绕（32 位计数器跨 4 GiB 后整帧流量丢失）**：`MIB_IFROW.dwInOctets / dwOutOctets` 是 `DWORD`（u32），单卡累计过 4 GiB 必然回绕。旧实现把各接口计数器先求和再和上一帧求和值做 `saturating_sub`：一旦某张卡回绕、它丢掉的量又超过其他卡这一帧的增量（单卡回绕、其他卡空闲时就是这种情形），求和值反而变小，`cur < prev` 被钳成 0，**这一帧所有卡的流量一起归零**，受牵连的不止回绕那张卡；即便没钳到 0，那帧也是少算而非算对。现在改为逐接口保存上一帧 `(dwIndex, in, out)`，逐卡做 `wrapping_sub` 环绕折算后再聚合：单卡跨 2^32 那帧能算出真实增量（例：4,294,967,000 → 1,000 得 1,296 字节），未回绕的卡不受牵连；单帧增量超过按链路速率折算的上限（帧字节 × 1.25，下限 1 MiB）视为计数器复位 / 驱动抖动，钳 0，不喷峰值。正常帧（`cur ≥ prev` 且增量未超上限）数值与旧实现完全一致。（`src/metrics.rs`、新增 `src/netwrap.rs`）
- **P10-C README 磁盘行与实现对齐**：原文写「需要管理员权限，否则该模块自动隐藏」，但代码是三态保留段——未取得权限时不隐藏、标题显示「I/O 统计需管理员权限」，菜单关闭时标题显示「磁盘 I/O 已关闭（菜单可开启）」。改成如实描述，与上一版 GPU 行同一口径。（`README.md`）

### 结构
- 新增 `src/netwrap.rs`：只放两个不依赖任何 Windows / FFI 类型的纯函数（`wrap_delta_u32`、`net_aggregate`），供 Linux 侧 harness 用 `include!` 直接编译**同一份源码**断言，不在仓库里复制一份等价实现。`src/main.rs` 只加一行 `mod netwrap;`。
- 未动：ini 字段名与解析口径、注册表 Run 键路径与键名、`#[repr(C)]` FFI 布局、`GpuInfo` / `Metrics` 字段名与类型、`src/winapi.rs`、`src/ui.rs` 渲染。

### 构建产物
- 交叉编译产物（`perfmon.exe`，发布资产名 `PerfMon.exe`）：360,960 字节，sha256 `c501bab3eff208a835ab2d4ed53a65b508c45b42a0c4504433c4821499b1cff9`（x86_64-pc-windows-gnu，release）。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。本机构建不可字节复现（PE 头 `TimeDateStamp` / `CheckSum` 会差几字节），哈希仅作记录，不用于跨版本相等性比对。
- 本轮产物体积比 v1.0.9 的 360,448 字节多 512 字节，来自新增的逐接口行表与环绕折算路径。

### 测试
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings`：退出码 0、0 告警。
- Linux harness（`plans/harness/plan10_net_wrap.rs`，用 `include!` 引入真实的 `src/netwrap.rs`，`rustc --edition 2021 -O` 编译）：编译退出码 0、运行退出码 0，输出 `ALL PLAN10 WRAP CHECKS PASSED`。六类断言全部通过：正常增量（10,000 / 3,000）、恰好跨 2^32（4,294,967,000 → 1,000 得 1,296）、单帧超大增量超上限钳 0、仅部分网卡回绕（10,000 + 1,296 = 11,296）、`dt = 0` 钳 1 不 panic、首帧无 prev 不计增量。
- 二进制字面量核对**本轮不适用**：本次改动没有新增任何用户可见字符串，且 crate 未引用 `CARGO_PKG_VERSION`，产物里既没有 `1.0.10` 也没有 `1.0.9` 字面量（两条均实测命中 0 次），无法用「新字面量命中 / 旧字面量不命中」验证。功能证据是上面那条指向真实源码的 harness。
- crate 内 `#[cfg(test)]` 单测在本机跑不了（PE 不可运行、host Linux 缺 Windows 导入库，基线同现），本轮未跑 `cargo test`，不声称单测通过。

### 本轮没做什么 / 没验证什么
- 没做：`GetIfTable2` + `MIB_IF_ROW2` 换 64 位计数器 API（真机不可验，CHANGELOG `P2-05` 已登记顺延）；N4 类「`cur ≥ prev` 但异常大跳变」的虚高防护；高 DPI / 多屏 / 拖拽（D5）。
- 没验证：**Windows 真机零运行**——逐接口配对、miniport 别名去重、回绕帧的真实速率与会话累计显示、`cap` 在真实链路速率下是否过严过宽，均未在真机观察。已知边界：多卡同一帧同时回绕、单帧跨两圈（单帧读数无法区分一圈两圈）不做防护；README 的磁盘段三态描述未经真机行为复核。

## v1.0.9 — 2026-12-23

### 修复 / 加固
- **P9-A README 的 GPU 说明与实现对齐**：README 原先写「`nvml.dll` 不存在时该模块自动隐藏」，但代码从不隐藏——完整模式在 `o.gpu=true` 且 NVML 取不到时仍画 GPU 段，标题写「未检测到 NVIDIA GPU」、下面再提示 NVML 不可用。改成如实描述。只动 README 这一行，没有把代码改成「真隐藏」（那是对外行为变更）。（`README.md`）
- **P9-C1 精简模式的 GPU 行不再把「开着但取不到」说成「未启用」**：精简模式原来只有一句「未启用 / 不可用」，而 `m.gpu == None` 同时覆盖「菜单里关了 GPU 监控」和「监控开着但 NVML 取不到」两种情形，后者会让用户以为是自己关掉的。现在按菜单开关分支：`o.gpu == true` → 「NVML 不可用」，`o.gpu == false` → 「未启用」。`Some` 分支、完整模式 GPU 段、采样口径与历史曲线均未动。（`src/ui.rs`）
- **P9-B 两条失败灰条共用占位 id 补注释说明（不拆）**：`ID_CONFIG_FAIL` 被「配置写入失败」「开机自启写入失败」两条灰条共用。核过分派表：两条灰条都是 `MF_GRAYED` 不可点击，`apply_menu` 没有任何分支匹配该 id，它也不承担图标 / tooltip / tip 语义——共用是有意安排。因此不在本轮拆 id（拆了只是给一个尚不存在的点击消费者补结构，且菜单构造路径无单测覆盖），改为在常量与灰条段各补一段注释把这件事钉死。（`src/main.rs`）

### 构建产物
- 交叉编译产物（`perfmon.exe`，发布资产名 `PerfMon.exe`）：360,448 字节，sha256 `a97a3c0ec8724c18f1eec6994e774824ae06403b82db3e5e2f0a22b283e51750`（x86_64-pc-windows-gnu，release）。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。本机构建不可字节复现（PE 头 `TimeDateStamp` / `CheckSum` 会差几字节），哈希仅作记录，不用于跨版本相等性比对。产物仅在本机交叉编译通过，未在 Windows 真机运行验证。

### 测试
- `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings`：退出码 0、0 告警。
- 二进制字面量核对：旧复合串「未启用 / 不可用」在产物中命中 0 次、源码无残留；「NVML 不可用」命中 2 次（精简模式新分支与完整模式既有提示）；单独「未启用」命中 1 次（精简模式关闭分支）。
- 本轮三条都是文案 / 注释 / 文档，没有新增可自动化断言的行为分支；crate 内 `#[cfg(test)]` 单测在本机跑不了（PE 不可运行、host Linux 缺 Windows 导入库，基线同现），本轮只过 clippy 类型检查，不声称单测通过。

## v1.0.8 — 2026-12-22

### 修复 / 加固
- **P8-A GPU 不可用提示去掉过时子句**：`o.gpu=true` 但拿不到 NVML 时，面板会画一句「NVML 不可用（非 N 卡 / 驱动未装 / 菜单已关闭）」。其中「菜单已关闭」描述的是关掉 GPU 监控的情形，而那种情形根本进不到这个分支——留着只会让人以为菜单状态出了问题。现在只留「NVML 不可用（非 N 卡 / 驱动未装）」。只改这一个字符串，分支结构、`GpuInfo` 字段与采样口径未动。（`src/ui.rs`）
- **P8-C 退出路径去掉无消费者的标志写入**：退出前原本还有一句 `a.config_failed = config_failed_after_save(save_config(...))`，赋值后 App 立刻被 drop，没有任何代码再读这个标志。现在只保留 `save_config` 的 ini 落盘副作用、不再写标志，并在代码里注明原因（ini 里本来就没有这两个标志，下次启动的自启态由注册表重新探测）。`save_config` 本体、`config_failed_after_save` 与另外三处调用点未动。（`src/main.rs`）

### 构建产物
- 交叉编译产物（`perfmon.exe`，发布资产名 `PerfMon.exe`）：360,448 字节，sha256 `39123ba57bcee57d58d6107635f34da84a904216a48655b46e2d337838f0d87d`（x86_64-pc-windows-gnu，release）。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。本机构建不可字节复现（PE 头 `TimeDateStamp` / `CheckSum` 会差几字节），哈希仅作记录，不用于跨版本相等性比对。产物仅在本机交叉编译通过，未在 Windows 真机运行验证。

### 测试
- 本轮无新增可自动化断言的行为分支（一条是界面文案、一条是删除死写）；`cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` 退出码 0、0 告警。crate 内 `#[cfg(test)]` 单测在本机跑不了（PE 不可运行、host Linux 缺 Windows 导入库，基线同现），本轮只过 clippy 类型检查。

## v1.0.7 — 2026-12-21

### 修复 / 加固
- **P7-01 开机自启失败在菜单上可见**：`App` 新增进程内标志 `autostart_failed`（不写进 ini、不持久化——勾选态每次启动都由注册表重查，持久化会复活陈旧告警）。`ID_AUTOSTART` 切换失败只置这个标志，不再借用 `config_failed`；菜单灰条改为 `config_failed` 与 `autostart_failed` 两条独立判断，可同时出现。上轮（v1.0.6）只把失败写进了 `%TEMP%\perfmon_panic.log`，界面上看不见，这条补的是界面。（`src/main.rs`）
- **P7-01b 配置写盘失败标志方向订正**：`save_config()` 写盘成功返回 `true`、失败返回 `false`，而四个调用点（`apply_menu`、两处窗口鼠标消息、退出保存）把返回值直接赋给语义为「写盘失败」的 `config_failed`，方向是反的——改过菜单项之后，写盘成功反而让菜单灰条一直误报「配置写入失败」，真正写失败时反而不提示。现经纯函数 `config_failed_after_save()` 取反后赋值，`save_config()` 本体、返回契约与 ini 文本格式均未改。（`src/main.rs`）
- **P7-02 磁盘 I/O 手动关闭时的标题误报**：磁盘段标题原先只看 `disk_io_ok`，把「用户关掉了 I/O 统计」和「开着但取不到（需管理员权限）」混成一句「I/O 统计需管理员权限」。现按 `(disk_io, disk_io_ok)` 三态分流：关闭 → 「磁盘 I/O 已关闭（菜单可开启）」；开启但失败 → 「I/O 统计需管理员权限」；正常 → `R/W` 速率。采样口径、分卷行布局、历史曲线门控均未动。（`src/ui.rs`）

### 构建产物
- 交叉编译产物（`perfmon.exe`）：360,448 字节，sha256 `3db431621007ff725edd24a70a521249a99e0bb63cefbb56f0c20a41456fbd90`（x86_64-pc-windows-gnu，release）。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。产物仅在本机交叉编译通过，未在 Windows 真机运行验证。

### 测试
- 新增 crate 内单测：菜单灰条四态（`menu_notes`）、写盘结果 → 失败标志两侧（`config_failed_after_save`）、磁盘标题三态（`disk_io_head`）。本机 `cargo test` 测试二进制因缺 Windows 导入库无法链接（基线同现），单测只经 `clippy --all-targets` 类型检查；断言另以纯逻辑 harness 在 Linux 真实跑通，且先跑出旧逻辑的红证据再跑绿。

## v1.0.6 — 2026-12-20

### 修复 / 加固
- **P6-01 GPU 占用率百分比失败哨兵**：`GpuInfo` 新增 `util_ok`（与 `mem_ok` / `power_ok` 同排同口径），仅当 `nvmlDeviceGetUtilizationRates` 返回 0 时置 true；核心占用率与显存占用率两个百分比改走新增的 `util_pct()` 映射，调用失败显示 `n/a`，真实空载 0% 仍显示 `0%`，不再把「取不到」混同「显卡真空闲」。条形与历史曲线的数值口径未动。（`src/metrics.rs`、`src/ui.rs`）
- **P6-02 开机自启写入失败留痕**：`ID_AUTOSTART` 切换失败原先把标志位置上就算完，日志里什么都没有；现在失败分支追加一条 `log_config_failure("开机自启写入失败（注册表权限受限），勾选未变更")`，写进 `perfmon_panic.log`，勾选状态与注册表键名 `RustPerfMonitor` 未变。（`src/main.rs`）

### 构建产物
- 交叉编译产物（`perfmon.exe`）：360,448 字节，sha256 `65842c6eb033287c2b9dfb16d384cbe028926b6a95f7dbad7057728fdda8cfe8`（x86_64-pc-windows-gnu，release）。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。产物仅在本机交叉编译通过，未在 Windows 真机运行验证。
- `P6-03`（磁盘 I/O 手动关闭时标题误报「需管理员权限」）本轮未做，留待下一轮。

## v1.0.5 — 2026-12-20

### 修复 / 加固
- **P5-01 磁盘已用容量饱和减法**：`used` 由裸 `total - free` 改为 `saturating_sub`，与同模块内存已用口径一致；`free > total` 的异常上报不再下溢绕回成超大值，磁盘行「已用 / 总量」与百分比条口径不再脱节。（`src/metrics.rs`）
- **P5-02 GPU 显存 / 功耗失败哨兵**：`GpuInfo` 新增 `mem_ok` / `power_ok`，仅在该路 NVML 调用失败时置 false，界面走 `n/a`；调用成功且真实值为 0 时仍照常显示 `0 B` / `0 W`。显存占用百分比（`mem_util`）来自另一路调用，本轮未加哨兵，失败仍显示 `0%`。（`src/metrics.rs`、`src/ui.rs`）
- **P5-03 托盘图标加载失败留痕**：`LoadIconW` 返回 NULL 时走既有 `log_config_failure` 通道记一条，托盘退化为无图标；不弹窗、不退出。（`src/main.rs`）
- **P5-04 定时器创建失败留痕**：`SetTimer` 返回 0 时同样记日志；采样间隔与 `KillTimer` 口径未动。（`src/main.rs`）

### 构建产物
- 交叉编译产物（`perfmon.exe`）：359,936 字节，sha256 `7d67105a4ac88e45c3741188cf7106744f8c42f2ee90c2f4f5fcd1fe6fe5adfd`（x86_64-pc-windows-gnu，release）。链接阶段 `corrupt .drectve at end of def file` 为 mingw 基线噪声，非本轮引入。产物仅在本机交叉编译通过，未在 Windows 真机运行验证。

### 测试
- 新增 2 个纯逻辑单测（`disk_used` 饱和减四边界、显存/功耗 n/a 映射两侧）。本机 `cargo test` 测试二进制因缺 Windows 导入库链接失败（基线同现），单测只经 `clippy --all-targets` 类型检查，断言另以纯逻辑 harness 在 Linux 真实跑通。

## v1.0.4 — 2026-12-19

### 修复 / 加固
- **P4-01 磁盘占用百分比钳制**：`disk_pct()` 在计算处钳到 0–100%，文本与条带共用同一值；`used > total` 时不再显示超过 100% 或把条带顶出面板。（`src/ui.rs`）
- **P4-02 磁盘 I/O 关闭期间不补零**：新增 `push_or_repeat()`，历史为空跳过该帧、非空沿用上一帧值，消除重开后的零值断崖；网络分支未动。（`src/metrics.rs`）
- **P4-03 名称截断不切断字形重音**：新增 `truncate_chars()`，截断点落在基字与组合附加符号之间时去掉被切半的字形；长度未超上限的名称原样返回。（`src/ui.rs`）
- **P4-04 托盘提示翻转即时刷新**：新增 `should_refresh_tip()`，失败态翻转当帧重建 tip，其余帧仍按 10 tick 批量刷新。（`src/main.rs`）

### 构建产物
- 交叉编译产物（`perfmon.exe`）：359,936 字节，sha256 `d6bcad51415b3a3aa402e3d08e11c0be1a08a5ffc1bdbab8116f21d20aef81f6`。未在 Windows 真机运行验证。

## v1.0.3 — 2026-12-18

### 修复 / 加固
- **P3-01 精简模式 GPU 温度哨兵外露订正**：温度查询失败时哨兵值 `-1` 不再显示为 `-1°C`，与完整模式同口径显示 `n/a`；利用率、功耗既有口径未动。（`src/ui.rs`）
- **P3-02 自身 CPU 占用按整机容量归一**：`self_usage` 分母乘 `ncpu`，与 TOP5 进程归一化口径一致；多核高负载时自身占用不再被 100% 异常顶死，保留 100% 上界保护。（`src/metrics.rs`）
- **P3-03 空进程名 PID 兜底**：快照 `szExeFile` 为空时 TOP5 左列回退显示 `PID <pid>`，复用已采集的 `pid` 字段；有名进程呈现与 18 字符截断规则不变。（`src/metrics.rs`、`src/ui.rs`）

### 构建产物
- 本机交叉编译产物（`perfmon.exe`）：358,912 字节，sha256 `ffef1a799976be2f01107b23f947c834440635a65837633b5c239d0f101d6b46`（x86_64-pc-windows-gnu，release；版本号 1.0.3 的重新构建；链接阶段有一条 mingw 基线噪声 `corrupt .drectve at end of def file`，可接受，非本轮引入）。产物仅在本机交叉编译通过，未在 Windows 真机运行验证。

### 未验证项（Windows 真机行为一律未验证）
- 无温度传感器 / 受限进程等边界场景下，精简模式温度行与 TOP5 空名兜底的实际呈现，未在 Windows 真机验证。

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
