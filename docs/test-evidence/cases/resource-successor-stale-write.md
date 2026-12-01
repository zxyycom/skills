### Case RESOURCE-SUCCESSOR-STALE-WRITE-001: 基版或目标号变化时拒绝旧换件计划

Tests:
- `test:0b111ba0a05d2b6bc2dc26649528ea1a0a95bf3ca490279fefbb683f39ccd8c8`

Tags:
- `resource-records`

Contract:
- 预览后基版订正或目标 ID 已由他人占用，旧摘要不能授权导入、发布或更新卡片。

Proves:
- 以两种独立的合法写入让已获预览失效，再提交原换件请求；分别核对摘要错误或 ID_CONFLICT，并比较 Add 与索引替换的次数、整组卡和索引字节均无变化。
