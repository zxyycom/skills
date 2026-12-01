### Case RESOURCE-SUCCESSOR-SDK-READBACK-001: 内置 API 的展示更新须由独立同 ID 读取确认

Tests:
- `test:757b3a8d062eaf85fd101235074bbb1239d99a696def45ead3fd3e706ef44fb8`
- `test:b985b666315a34388fc4ca3cce6a25442ac42f63951d4e723c1ac5bd4564f26a`

Tags:
- `resource-records`

Contract:
- 以更新后的同 ID 卡片实况判定成功，而非信任更新响应或重复 POST。仅可改原卡名称和受管备注。

Proves:
- 隔离传输先保存再报错：写后 GET 确认目标，再核验、重放均不增加更新；比较整卡、索引和原件，只改批准的两个字段。
- 反例让更新成功回显目标，但独立 GET 仍返回旧卡；同步失败，实际卡不变，且仅一次更新、零导入、零索引替换。
