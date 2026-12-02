### Case INVESTIGATION-STAGE-UNREFERENCED-SYMLINK-001: 零引用完整所选树拒绝初始符号链接

Tests:
- `test:b8194c40dd47783e008bd2cad2de4701bfe0404aa9715476b108d31d3f3148f0`
- `test:b9605ff83fe01601a7ffb5d335cd625f39180068ccf0af60b2a0db8d58cdada1`

Tags:
- `investigation-report`

Contract:
- 所选报告无资源引用时，domain stage 仍须拒绝所选资源根、owner 或其树成员中的符号链接。

Proves:
- Unix 真实文件系统验证资源根与选中 owner 不能为链接；真实 Git 中选中树成员为外部链接时 domain 拒绝，索引字节不变。
