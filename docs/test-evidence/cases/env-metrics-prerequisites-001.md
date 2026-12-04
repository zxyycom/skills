### Case ENV-METRICS-PREREQUISITES-001: 环境入口报告 SCC 缺失与探测失败

Tests:
- `test:161cc89f82e70a17ed18452bf20b8eee9e61b6fe1727b44ed1af6c4ba4ac1849`

Tags:
- `repository-tooling`

Contract:
- SCC 是外部前置工具。缺少它时，`setup` 应在配置仓库前提示如何取得所需版本；已找到但无法运行时，`check` 应报告探测错误。

Proves:
- 缺少 SCC 时，`setup` 退出 1，标准错误给出 SCC 4.0.0 的恢复命令。Git hook 路径仍未配置，记录到的命令中没有安装器调用。
- SCC 可找到但版本探测失败时，`check` 退出 1，输出指出 SCC 探测出错。
