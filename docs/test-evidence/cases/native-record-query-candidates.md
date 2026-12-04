### Case NATIVE-RECORD-QUERY-CANDIDATES-001: 调查候选拒绝资源路径别名和链接

Tests:
- `test:203dc2ec1de15733a9cffe85facbcbee34a2a4a21f757ba6ce33e8f4c820eb93`
- `test:e5913b8c51fd69bdb648464129b1c89cc31b5851cf2dc96ed9275d2bfaa49772`

Tags:
- `record-rust`

Contract:
- 调查候选资源路径大小写不符或指向符号链接时，候选的资源不能标为就绪。

Proves:
- 候选查询对实际文件名 `Evidence.txt` 与引用 `evidence.txt` 报具体大小写问题并标为不就绪。
- Unix 候选查询发现所引用的资源是符号链接时报告链接问题并标为不就绪。
