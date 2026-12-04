### Case INVESTIGATION-RESOURCE-REVISION-001: 附件字节变化不改变调查索引

Tests:
- `test:fed4491bac9a037ab05fa2c031fc29254b6127153d2342da02331fa7a2e69203`

Tags:
- `investigation-report`

Contract:
- 资源地址保持时，附件字节不计入报告索引来源修订。

Proves:
- 恢复报告原资源链接后只改被链接文件的内容，完整同步报告不变且索引字节保持先前版本。
