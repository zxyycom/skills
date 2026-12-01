### Case RESOURCE-EAGLE-CURRENT-HISTORY-001: Eagle 旧指针与日常读取隔离

Tests:
- `test:278cd8ba5a61969990b69233bc2502e87fa4e8a4f576b3b468490bdfbe921372`
- `test:7ae1caa5d7c8d46f03b75ca8ba3afa303eb042725c408c2347c8067c10471f63`
- `test:90c863e45220922f4ec37a8d7433275d13352cdffb2d7fa763130a0f966e1dd0`

Tags:
- `resource-records`

Contract:
- Eagle 日常查询与应用写入必须先绑定固定索引条目；不回退到旧指针。检查旧指针须显式进入维护。

Proves:
- 真实 CLI 在未绑定固定 ID、但设置了合成伴随服务目录时，`show` 和 `batch --apply` 均在建立传输前以 `index-required`、退出码 1 拒绝。
- 合成库已有历史指针时，普通读取与登记准备都不查它；显式维护返回历史索引，未修改它。
- 同一合成库中两代旧索引按倒序返回且没有指针时，维护预演仍读出末代摘要；应用被拒绝，原条目保持不变，也没有生成本机索引副本。
