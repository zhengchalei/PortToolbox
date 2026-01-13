# ports-tui

跨平台端口监听查看器（TUI）。每秒刷新本机 TCP `LISTEN` 端口，并尝试关联 PID/进程名/用户/内存/可执行路径/命令行，便于快速定位“哪个进程占用了这个端口”。  
项目目录名是 `PortToolbox`，当前子项目为 `ports-tui`。

## 特性
- 实时刷新：默认 1s 刷新端口列表，Header 展示 CPU/MEM/PORTS 概览
- 端口分组：列表按 port 聚合（TCP4/TCP6/多地址合并为一行），详情按 PID 展开
- 过滤：按 `:` 进入筛选，按端口号或进程名匹配
- 详情面板：右侧展示更完整的信息（ADDR/EXE/CMD 等）
- 结束进程：选中后按 `k` 弹窗确认（`y` 正常结束，`f` 强制结束）
- 快照模式：`--snapshot` 输出一次性表格，便于脚本/排查

## 安装 / 构建
前置：Rust（建议最新 stable；本项目使用 2024 edition）。

- 构建：`cargo build`
- 本地安装（可选）：`cargo install --path .`

## 运行
- TUI 模式：`cargo run`
- 非交互快照：`cargo run -- --snapshot`
- 自动退出（便于回归验证）：`cargo run -- --run-seconds=10`

## 参数
- `--snapshot`：采集一次并打印（按端口分组摘要），不进入 TUI
- `--run-seconds <n>` / `--run-seconds=<n>`：运行 n 秒后自动退出

## 快捷键
### 列表模式（按端口分组，默认展示详情）
- `↑/↓`：移动选中
- `PgUp/PgDn`：翻页
- `Home/End`：首/尾
- `→`：打开详情
- `←`：关闭详情回列表
- `:`：进入筛选
- `k`：结束进程确认
- `r`：强制刷新
- `q` / `Ctrl+C`：退出

### 筛选模式
- 直接输入：过滤（端口号/进程名）
- `Enter`：确认并返回列表
- `Esc`：清空并退出筛选
- `Backspace`：删除一个字符
- `↑/↓`、`PgUp/PgDn`：仍可移动选中（便于边筛选边选）

### Kill 弹窗
- `y`：Normal（Unix: SIGTERM；Windows: `taskkill /PID <pid> /T`）
- `f`：Force（Unix: SIGKILL；Windows: `taskkill /PID <pid> /T /F`）
- `Esc`：取消

## 权限说明
- Windows：非管理员模式下，部分 PID/用户信息与结束进程可能失败，界面会提示“⚠ 权限受限”。  
- Linux/macOS：某些进程信息/结束进程可能需要更高权限。

## 平台支持
- Windows：WinAPI `GetExtendedTcpTable` 获取 TCP LISTEN 并绑定 PID
- Linux：解析 `/proc/net/tcp*`，通过 inode 反查 PID
- macOS：通过 `libproc` 枚举进程 FD socket

## 常见问题
- 为什么 PID 列显示 `2pids` 或 PID 为 `-`？
  - 同一端口可能被多个进程监听（或存在复用/不同协议栈）。可在右侧详情查看该端口下的 PID 列表。
- 为什么 PROCESS/USER 显示为 `-` 或 `<exited>`？
  - 采集端口与读取进程信息是两步，进程可能已退出，或权限不足。

## 目录结构
- `src/collector/`：各平台端口采集实现
- `src/ui.rs`：TUI 渲染
- `src/app.rs`：状态/过滤/选择逻辑
- `src/kill.rs`：结束进程实现
