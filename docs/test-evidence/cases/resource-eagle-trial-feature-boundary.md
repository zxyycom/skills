### Case RESOURCE-EAGLE-TRIAL-FEATURE-001: 日用构建隔离试验传输

Tests:
- `test:54d669c0689f99d2199d77717fb29a937bbffc969a128800a34595f4c4029c4b`
- `test:ae5e64402f2c88c7b6671f05bd9a9a7aecb7d28b791f1813bfd1566663516c54`

Tags:
- `resource-records`

Contract:
- 试验传输需要明确授权，默认构建不能启用非生产试验路径。

Proves:
- 缺少授权时不选择试验传输；默认构建即使收到试验授权，也在访问目标库之前拒绝。
