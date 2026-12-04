### Case RESOURCE-EAGLE-PUBLISHED-DISPLAY-FAILURES-001: 展示逐条报告提交结果并保护错库目标

Tests:
- `test:3fc3e13c87a33d9d283cc04a81a040685eddd0ca11b527bab07e05f501a3a1d5`
- `test:f0da1a2e7ae4662d03262bace16af2e4b7974ea2ce6b03498f8847767e3d84a8`

Tags:
- `resource-records`

Contract:
- 只在绑定库更新明确条目。各条目的提交结果独立，原生 API 接受请求时报告 `submitted`。

Proves:
- 合成同库中冲突绑定、删除条目、固定项不发写请求。传输层未发送报告 `notSubmitted`，显式拒绝报告 `rejected`，响应丢失报告 `unknown`，下一条仍可提交。
- 替身接受完整请求却少保存最后一个字符，首次操作报告 `submitted`。再次发起展示时，已匹配条目报告 `unchanged`，截断条目重新提交并保存全文。
- 逻辑库错误和原生元数据读取期间活动库切换均不发原生写请求。
