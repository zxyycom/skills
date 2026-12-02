### Case RESOURCE-EAGLE-CURRENT-HISTORY-001: Eagle 旧指针与日常读取隔离

Tests:
- `test:7ae1caa5d7c8d46f03b75ca8ba3afa303eb042725c408c2347c8067c10471f63`

Tags:
- `resource-records`

Contract:
- Eagle 日常查询与应用写入必须先绑定固定索引条目；不回退到旧指针。旧指针诊断限隔离维护试验构建。

Proves:
- 真实 CLI 在未绑定固定 ID、但设置了合成伴随服务目录时，`show` 和 `batch --apply` 均在建立传输前以 `index-required`、退出码 1 拒绝。
