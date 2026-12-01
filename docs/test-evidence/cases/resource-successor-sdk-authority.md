### Case RESOURCE-SUCCESSOR-SDK-AUTHORITY-001: CLI 只按当前索引、原卡身份和受管原件更新展示

Tests:
- `test:05f42b8ececd550f8c89faa456ebfc95109ddc673265ce8f52c2b0efe887cfd0`
- `test:233b55fb730b8bdf10ea7317b37b71a4fc72a928cf623fddfd7511924a54774f`
- `test:4b41ece575b8a7f4fce79ac5cfa7edf6018d49b48e747c4f2e2e33e395d6563c`

Tags:
- `resource-records`

Contract:
- 必须在当前固定修订找到同一受管原卡与展示计划，并验明活动库及原件。该约束由 CLI 在发起 Web API 更新前执行。

Proves:
- 改动计划标题、指定过时修订、让计划中的卡脱离索引文件绑定、或改变原件字节，均不能发出卡片更新。
- 缺 filename 的旧备注即使卡名和字节相符，只要实际 basename 不符便不写。恢复同名原件后只更新一次，备注不补造文件名。
- 在读卡时切换 Web API 活动库，CLI 报错，整卡不变且未发出更新。
