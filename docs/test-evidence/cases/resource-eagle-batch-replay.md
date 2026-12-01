### Case RESOURCE-EAGLE-BATCH-REPLAY-001: 批量登记身份与中断恢复

Tests:
- `test:11fe1d6ccc885bd93151db0da070f2786360d5c278b9624c40f10168eb637514`
- `test:47a2fe531b483f3432223b46a1da0afd9858018754cf321c92484ff5acb55a3f`
- `test:bf282630e661cf79e3560dc8444014b0aa240df5bb31669f7ac2333920d42c90`
- `test:fa8d435295293dce7e0dd6719dbfa909c454a0c70e445db4e51c7d5accc8314e`

Tags:
- `resource-records`

Contract:
- 批次身份绑定完整请求和原件；已生效前项不回滚，重放不能重复导入或发布。

Proves:
- 隔离适配器按顺序领号、跨 ID 发后继；重放不重复写，改内容或原件复用批次键被拒绝。
- 部分失败补齐前置后续跑；导入结果未知时不重复 Add，验真后可继续后项。
- 后项已发布但展示失败时前项只移交展示责任；后项仍失败保持 unknown，恢复后不重复业务写入。
