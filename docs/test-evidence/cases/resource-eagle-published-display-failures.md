### Case RESOURCE-EAGLE-PUBLISHED-DISPLAY-FAILURES-001: 展示逐条确认与错库保护

Tests:
- `test:3fc3e13c87a33d9d283cc04a81a040685eddd0ca11b527bab07e05f501a3a1d5`
- `test:f0da1a2e7ae4662d03262bace16af2e4b7974ea2ce6b03498f8847767e3d84a8`

Tags:
- `resource-records`

Contract:
- 只在绑定库更新明确条目；原生元数据失败或结果未知不修改发布输入，也不阻断其他条目。

Proves:
- 合成同库中冲突绑定、删除条目、固定项不发写请求；未发送为失败，失联为未知，其他正常条目继续。
- 替身显式拒绝更新时报告失败；另一条目回显完整请求却少保存最后一个字符，独立回读发现不符并报告未知。撤去故障后，补展示保存全文，不重写已匹配条目；不模拟或测量 Eagle 容量。
- 逻辑库错误和原生元数据读取期间活动库切换均不发原生写请求。
