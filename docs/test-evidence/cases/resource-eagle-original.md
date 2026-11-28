### Case RESOURCE-EAGLE-ORIGINAL-001: Eagle 原件范围与身份

Tests:
- `test:e52e7ecb21e9c000b71a7426d29f3c16d3c88c2cf5dffc99f91d4835a036f2dd`

Tags:
- `resource-records`

Contract:
- 只读取绑定库内的匹配原件，不以同名文件、外部文件或损坏 bytes 代替。

Proves:
- 用真实私有文件模拟篡改和库外原件路径，分别验证摘要和物理库边界拒绝。
