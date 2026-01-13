# ports-tui

跨平台端口监听查看器（TUI）：每秒刷新 TCP `LISTEN` 端口，并关联 PID/进程信息。

## 运行
- TUI 模式：`cargo run`
- 非交互快照：`cargo run -- --snapshot`
- 自动退出（便于验证）：`cargo run -- --run-seconds=10`

## 主要按键
- 列表模式（默认）：`↑/↓` 移动；`PgUp/PgDn` 翻页；`Home/End` 首尾；`→` 打开详情；`←` 关闭详情
- 筛选模式：在列表按 `:` 进入；直接输入过滤；`Enter` 确认退出；`Esc` 清空并退出
- 结束进程：列表按 `k` 打开确认；弹窗内 `Y`=Normal `F`=Force `Esc`=Cancel
- 通用：`r` 刷新；`q`/`Ctrl+C` 退出
