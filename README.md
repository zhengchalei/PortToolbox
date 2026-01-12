# ports-tui

跨平台端口监听查看器（TUI）：每秒刷新 TCP `LISTEN` 端口，并关联 PID/进程信息。

## 运行
- TUI 模式：`cargo run`
- 非交互快照：`cargo run -- --snapshot`
- 自动退出（便于验证）：`cargo run -- --run-seconds=10`

## 主要按键
- Edit 模式（默认）：直接输入过滤；`Tab/Enter` 进入导航；`Esc` 清空
- Navigation 模式：`j/k` 或 `↑/↓` 移动；`g/G` 首尾；`PgUp/PgDn` 翻页
- 通用：`K` 结束进程（弹窗里 `Y`=Normal `F`=Force）；`D` 详情；`R` 刷新；`Q`/`Ctrl+C` 退出
