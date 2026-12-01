### Case RESOURCE-EAGLE-CURRENT-HISTORY-001: Eagle 旧指针与日常读取隔离

Tests:
- `test:7ae1caa5d7c8d46f03b75ca8ba3afa303eb042725c408c2347c8067c10471f63`
- `test:90c863e45220922f4ec37a8d7433275d13352cdffb2d7fa763130a0f966e1dd0`
- `test:d08f27dca07f1ca66d4090042021349846c9c22c3ab4e5da9371d9bbff9d27fc`

Tags:
- `resource-records`

Contract:
- Eagle 日常查询与应用写入必须先绑定固定索引条目；不回退到旧指针。检查旧指针须显式进入维护。

Proves:
- 真实 CLI 在未绑定固定 ID、但设置了合成伴随服务目录时，`show` 和 `batch --apply` 均在建立传输前以 `index-required`、退出码 1 拒绝。
- 合成库已有历史指针时，普通读取与登记准备都不查它；显式维护返回历史索引，未修改它。
- 在专用旧指针夹具中比较 1 条和 12 条旧历史：无指针时只探测指针，预演无写入；测试专用路径将旧末端设置为读夹具的指针。损坏非当前祖先后仍能查到末端标题，transport 只使用指针标签和当前对象 ID。设置夹具指针不是生产写入证据。
