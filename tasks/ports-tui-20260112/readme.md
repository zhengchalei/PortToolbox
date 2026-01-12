# ports-tui 交付记录（task: ports-tui-20260112）

## 目标
- 实现一个跨平台 TUI：每秒刷新 TCP LISTEN 端口，并关联 PID/进程名/用户/内存。

## 关键决策
- 语言：Rust
- 默认分支：master
- 端口范围：仅 TCP LISTEN
- 进程结束语义：
  - Unix：Normal=SIGTERM，Force=SIGKILL
  - Windows：Normal=尽量温和结束（实现上会尽力映射），Force=强制结束

## 变更点
- 新增 Rust CLI/TUI 工程骨架（`Cargo.toml` / `src/*`）。
- 端口采集（Windows）：基于 `GetExtendedTcpTable` 获取 TCP LISTEN，并绑定 PID。
- 端口采集（Linux/macOS）：已写入实现代码；macOS 通过 `libproc` C API（FFI）枚举进程 FD socket。
- 信息绑定：使用 `sysinfo` 关联进程名/内存/可执行路径/命令行；Windows 下 USER 以 SID 形式展示。
- TUI：Header/Table/Footer + Detail 面板 + Kill 确认 Modal + 自适应列隐藏（<80 隐藏 USER/MEM/PROTO）。
- 交互：Edit/Navi 双模式；支持 `/`、`Tab/Enter`、`j/k`、`g/G`、`PgUp/PgDn`、`K/D/R/Q`。
- 增加 `--snapshot`：用于非交互验证（采集一次并打印）。

## 验证记录
- 已完成 `cargo build`，结果：成功（Windows）。
- 已完成 `cargo run -- --snapshot`，结果：成功输出 TCP LISTEN 列表（Windows）。
- 已完成 `cargo run -- --run-seconds=10`，结果：成功启动并自动退出（用于无交互观察/回归）。
- 已完成 `cargo check --target x86_64-unknown-linux-gnu`，结果：成功（编译验证）。
- 已完成 `cargo check --target x86_64-apple-darwin`，结果：成功（编译验证）。

## 交付说明
- 运行 TUI：`cargo run`
- 非交互采集：`cargo run -- --snapshot`
- 结束进程：在导航模式按 `K` 打开确认框，`Y`=Normal，`F`=Force，`Esc` 取消
