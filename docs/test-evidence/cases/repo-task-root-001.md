### Case REPO-TASK-ROOT-001: task-graph 短命令默认中央 root 并允许显式切换项目

Tests:
- `test:01ed9d38f492cb50319daa65903a2d504a41c187c8f4407814abdade5ad69c3e`

Tags:
- `repository-tooling`

Contract:
- `task-graph` 默认使用主工作树的项目根。显式指定另一个项目时，启动器使用该项目自己的 CLI 和索引。

Proves:
- 在关联工作树运行公开命令并省略 `--root`，CLI 的工作目录和收到的绝对根路径都指向主工作树。
- 从子目录调用启动器时，`--root=<相对路径>` 以启动器所在的工作树为基准；目标 CLI 的工作目录和收到的根路径均切换到目标项目。
- `--root` 缺值、重复指定根、显式传入 `--index` 三种请求均退出 1，标准输出为空，标准错误分别指出原因。
