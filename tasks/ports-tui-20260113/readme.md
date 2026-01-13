# ports-tui 交互优化（task: ports-tui-20260113）

## 目标
- 修复 Windows 下按键会触发两次（如输入 `d` 变成 `dd`）的问题。
- 简化交互：默认列表导航；方向键移动与打开/关闭详情；`k` 结束进程确认；`:` 进入筛选。
- UI 友好：表格 `PROCESS` 列和 Kill 弹窗的进程名过长时显示省略号，完整信息在详情中查看。

## 关键决策（交互规范）
- 模式
  - 默认：列表模式（可直接用方向键选择进程）
  - 筛选模式：用于输入过滤关键字
- 按键
  - 列表：`↑/↓` 移动；`PgUp/PgDn` 翻页；`Home/End` 首尾
  - 详情：`→` 打开详情；`←` 关闭详情回列表
  - 筛选：`:` 进入筛选；`Enter` 确认退出；`Esc` 清空并退出；`Backspace` 删除
  - Kill：`k` 打开确认；弹窗内 `y`=Normal，`f`=Force，`Esc`=Cancel
  - 通用：`q`/`Ctrl+C` 退出；`r` 刷新

## 风险与约束
- 使用 crossterm 的 `KeyEventKind` 过滤 `Release`，避免同一按键按下/抬起被当作两次输入。

## 验证记录
- 已完成 `cargo build`，结果：成功。
- 已完成 `cargo run -- --snapshot`，结果：成功输出 TCP LISTEN 列表。
- 已完成 `cargo run -- --run-seconds=3`，结果：成功启动 TUI 并自动退出（回归键位/显示）。
