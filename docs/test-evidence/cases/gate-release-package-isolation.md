### Case GATE-RELEASE-PACKAGE-ISOLATION-001: 发布包只写独占 staging

Tests:
- `test:1475f7f31d3c59cf8dd7c2525f1f403806fde531a4ff98b82ca77bc603b775b7`

Tags:
- `repository-tooling`

Contract:
- 生产打包入口只使用本轮独占新目录，不清空已有 `dist` 或旧 staging；不安全名称和目标冲突均不得覆盖已有内容。

Proves:
- 非法名称在创建 `dist` 前被拒绝。成功打包后，ZIP 位于本轮目录，原有输出保持不变；以同一目录名重试得到 `EEXIST`，首次 ZIP 和同目录的标记文件字节不变。
