### Case DECISION-LIST-ARGS-001: Decision show 列表校验分页与时间范围参数

Tests:
- `test:9e384b8c0a87b3e039b43a96a8b5b173bb1d056653e69f560eca9fc5aa497a96`
- `test:c209ce883e90a6cb1a1c72428c8adbcfa41fed5a6a6abec08fd89e32659a7fec`

Tags:
- `decision-records`

Contract:
- Decision show 的列表模式公开 createdAt 范围、状态、对齐和分页；非法时间范围、分页值和重复 limit 应拒绝。

Proves:
- 真实 CLI 的 help show 公开 created-from、created-to、status、alignment、limit、offset 和 detail。
- 真实 CLI 对非法或逆序时间、limit 0/1001、负 offset 和重复 limit 均退出 2 且 JSON ok 为 false；未覆盖所有重复选项。
