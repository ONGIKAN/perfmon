#!/usr/bin/env bash
# 编译并运行 netwrap 纯函数 harness。退出码落到日志文件，不被管道吞掉。
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")"

BIN="$(mktemp /tmp/netwrap_checks.XXXXXX)"
LOG="$(mktemp /tmp/netwrap_checks.XXXXXX.log)"
trap 'rm -f "$BIN" "$LOG" "$LOG.exit"' EXIT

rustc --edition 2021 -O netwrap_checks.rs -o "$BIN"

set +e
"$BIN" > "$LOG" 2>&1
rc=$?
set -e
echo "$rc" > "$LOG.exit"

cat "$LOG"
exit "$rc"
