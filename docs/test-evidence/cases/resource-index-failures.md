### Case RESOURCE-INDEX-FAILURES-001: 来源校验或 Windows 替换失败保留旧资源索引

Tests:
- `test:13c77d9d56131e995b1ed0cbcc119a9b8dec0cacc873cc279639ede5166d86be`
- `test:b5a888e2ce21a92cfd42d1bccb2159753e0e3e1505cd7f8cf2bdd1d004a5853f`

Tags:
- `resource-records`

Contract:
- 无效来源或发布写入失败均不能替换已有资源索引。

Proves:
- 实际重复 ID 的源记录令重建失败并保留索引字节；Windows 上只读索引导致实际替换失败，恢复属性后旧字节不变。
