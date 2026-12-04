### Case GATE-RELEASE-SNAPSHOT-TOCTOU-001: authorization 与打包使用 prepare 捕获的同一 snapshot

Tests:
- `test:557c6b091e4316d21a90cdb062410de1e241ce84082341d86c8b20860fe8cfc3`

Tags:
- `repository-tooling`

Contract:
- prepare 一次捕获 Git pending snapshot 并固定版本基线；authorization 与 `pack:skills` 只消费该内存 snapshot。

Proves:
- 临时 Git 仓从 v1 暂存 v2，在真实 prepare 完成后把 index 改为内容不同且未提版的 v1；授权仍通过，默认打包入口只生成一个独占 staging，zip 的 SKILL.md 字节等于捕获的 v2。
- 该次 Run 的公开 snapshot 不包含私有 handoff 或嵌入的 snapshot 字段。
