### Case DECISION-EVOLVE-DISCARD-RECORDED-FLAG-001: Evolve 删除已记录前序需要明确确认

Tests:
- `test:9109869a5094b2240c8b089cf150f7b372f9c15cbc75693355d687bba15b3242`

Tags:
- `decision-records`

Contract:
- 请求删除已记录前序而没有明确确认时，evolve 预检必须拒绝。

Proves:
- 提交前序到私有 Git 后，未确认的预检返回 `history-confirmation`，诊断定位该前序并提示 `delete_recorded: true`，前序原字节不变。
