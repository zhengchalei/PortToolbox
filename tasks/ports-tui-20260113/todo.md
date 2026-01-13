[x] 修复按键重复触发（忽略 KeyEventKind::Release）
[x] 默认进入列表模式（非筛选输入）
[x] 列表：↑/↓ 移动选择；PgUp/PgDn 翻页；Home/End 首尾
[x] 详情：→ 打开详情；← 关闭详情回列表
[x] 筛选：: 进入筛选；Enter 确认退出；Esc 清空并退出；Backspace 删除
[x] Kill：k 打开确认；y 确认；Esc 取消（保留 f=Force 可选）
[x] 显示：PROCESS 列与 Kill 弹窗按宽度截断（省略号）
[x] 更新底部帮助与 README 按键说明
[x] 验证：cargo build
[x] 验证：cargo run -- --snapshot
[x] 验证：cargo run -- --run-seconds=3（手动交互回归）
[ ] Git：提交并合并回 master
