### Case DECISION-STAGE-EXPECTED-PATH-EVIDENCE-001: 预期路径的失败不能被同 ID 他处来源遮蔽

Tests:
- `test:7f450de54f7eb32398ad70206830a60d65f95e185d1b06d8f1499a56be8f0d9f`
- `test:ad80a980fbde7c0523cea1c3a7675872792c22f11d398027249a3c8b0b60bc8a`

Tags:
- `decision-records`

Contract:
- 工作区发布索引指向的所选来源身份不符时，不能以其他路径的同 ID 来源掩盖错误。

Proves:
- 真实文件系统采集在预期位置缺失或为 Unix 根外链接时拒绝，另一个同 ID 文件保持不变；逻辑测试校验错误身份、投影变更和仅正文变更。
