### Case GATE-RELEASE-SNAPSHOT-TOCTOU-001: 版本授权与打包使用准备时捕获的内容

Tests:
- `test:557c6b091e4316d21a90cdb062410de1e241ce84082341d86c8b20860fe8cfc3`

Tags:
- `repository-tooling`

Contract:
- 准备阶段固定待发布内容和版本基线。此后索引变化不能改变授权依据或最终制品。

Proves:
- 在 v1 基线上暂存 v2，完成准备后，再暂存内容不同且未提版的 v1。授权仍通过；直接回读 Git 索引得到后来的 v1，解开 ZIP 得到的 `SKILL.md` 字节仍是准备时的 v2。
- 序列化后的公开运行结果不含私有交接字段 `handoff` 或内嵌的 `snapshot` 字段。
