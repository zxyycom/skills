### Case DECISION-BODY-EMPTY-001: 决策正文的采用值必须同行

Tests:
- `test:8ce1fc1b8d1c9ca171604664041ffbf4c585c7fe1d3b2898baaef6c31d0f69c8`

Tags:
- `decision-records`

Contract:
- `采用` 标签所在行缺少实际选择时，不能把下一行的内容当成字段值。

Proves:
- `- 采用: 选择` 可通过正文评估；把“选择”移到下一行后正文未就绪，并报告 `采用` 字段错误。
