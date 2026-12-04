### Case NATIVE-RECORD-RESOURCE-DIRECTORY-001: Unix 资源目录缓存仍复查精确名称和链接类型

Tests:
- `test:3849f1b16b4a6709887b501108597d7dbd0c4d7d6169c6ab252ffc8b71f4f0e7`

Tags:
- `record-rust`

Contract:
- 资源检查不得把大小写折叠缓存或未改目录版本误当作实际成员与类型证明。

Proves:
- Unix 临时目录仅有异大小写的 `File.txt` 时报告 `actual path casing`，新增同折叠名的精确文件及普通成员后可正常查询；模拟目录版本未变时新增叶子链接仍被拒绝，目录链接也被识别为不安全。
