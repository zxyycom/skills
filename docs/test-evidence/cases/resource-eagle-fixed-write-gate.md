### Case RESOURCE-EAGLE-FIXED-WRITE-GATE-001: 固定索引写入能力缺失时不写

Tests:
- `test:f5b17d23c9846e4e0666184dcf97f71d59f7f8f7a2adb7d3c7d68b2e6767a3e7`

Tags:
- `resource-records`

Contract:
- 未提供固定 ID 替换能力时拒绝写入。

Proves:
- 固定索引夹具不提供替换能力，准备阶段拒绝，未导入、更新或替换任何对象。
