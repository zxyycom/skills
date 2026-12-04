### Case GATE-LAYOUT-IDENTITIES-001: 结构验证跟踪空目录和资源类型

Tests:
- `test:25d1d3392fb38e3993ae59a5480d7ab1bbe8c7644a7c82f9cd930a27797d8c2f`

Tags:
- `repository-tooling`

Contract:
- 结构校验输入必须覆盖技能集合与可选资源路径的存在性和文件类型，不依赖已存在入口文件内容变化。

Proves:
- 不依赖 Git 路径列表，新增空技能目录、重命名该目录、新增资源目录和用同名普通文件替换该资源目录，都使计划选择结构验证。
