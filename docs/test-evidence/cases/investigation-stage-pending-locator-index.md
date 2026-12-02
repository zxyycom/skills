### Case INVESTIGATION-STAGE-PENDING-LOCATOR-INDEX-001: domain 按必要性消费 pending 定位索引

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain scope 使用可用的 pending 索引补充所选记录旧位置；pending 索引损坏时在独立可信 locator 足够定位的情况下仍可处理，且保持 pending 索引和未选内容。

Proves:
- 一次真实 domain 事务用 P 索引删除仅存在于 pending 的非 canonical 位置，并在 H/P/W 三处定位分别不同时清除 H/P 旧位置、暂存 W 正文；P 索引原字节和未选内容保持。
