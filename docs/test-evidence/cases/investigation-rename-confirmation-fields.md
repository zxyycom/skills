### Case INVESTIGATION-RENAME-CONFIRMATION-FIELDS-001: 报告与候选更名确认字段互斥

Tests:
- `test:9d237ec650f74e3e8002e9144179ab58275b91deb19bc21a312b67962b3aec0a`

Tags:
- `investigation-report`

Contract:
- 一次 rename 请求只能填写一种对应身份类型的专用确认。

Proves:
- 解码拒绝同一请求同时出现正式确认 true 和候选确认 false；false 字段仍计为存在。
