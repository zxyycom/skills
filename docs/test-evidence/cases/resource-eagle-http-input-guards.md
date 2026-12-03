### Case RESOURCE-EAGLE-HTTP-INPUT-GUARDS-001: CLI 核对替换 token 和 Windows 本地路径

Tests:
- `test:e197761f5f41aadb4fe97112c83858358ffe272acc7414bc1b2be5eff219508e`

Tags:
- `resource-records`

Contract:
- 替换凭据须符合最小长度和 URL-safe 字符要求；替换路径只采用有盘符的本地普通路径表示。

Proves:
- 纯字符串检查接受 32 个合法字符，拒绝短值和回车；拒绝 UNC、扩展 UNC、设备路径和备用数据流，把扩展盘符路径转换为普通盘符路径。
