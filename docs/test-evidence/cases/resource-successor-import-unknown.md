### Case RESOURCE-SUCCESSOR-IMPORT-UNKNOWN-001: 看不见上次导入不能证明未执行

Tests:
- `test:6b126c25bc546167859b1db1f0385087ba849aa6a199b3cb98307e9928a061c7`
- `test:84ad91f15228a84a87370b2bddc3d13556b3f1af49508d81c9aa669b993132b8`
- `test:c9b3453016771708cdc1e7507b8050769851ea526f15c8ad5d3c6bbd95ac08d0`

Tags:
- `resource-records`

Contract:
- 未查到原件，或只命中登记标签、不能按条目 ID 验真时，不得据此再次导入。只有同一请求已有未决导入意图，才把该请求的写入结果报告为未知。
- 读取未决登记时保留旧字段缺省和允许的 null，拒绝无效的领号或沿革字段。

Proves:
- 模拟无可见原件的未确认 Add；原请求和另一项显式登记的预览均返回 IMPORT_UNCONFIRMED，观察 Add 次数仍为一，分配上界仍为零。
- 提交相同未决请求得到 unknown；另一键的竞争提交得到 not-applied。两者都不再导入或替换，含未决意图的索引修订不变。
- 在真实未决意图上分别替换领号与沿革字段，检查允许的旧格式和非法值；只读校验不增加导入或索引替换。
- 让带匹配标签的条目按 ID 不可读：同键未决重试返回 unknown / IMPORT_UNCONFIRMED，竞争键返回 not-applied，索引修订和写入次数不变；没有导入意图的独立库遇到同一标签命中则返回 not-applied / OBJECT_UNVERIFIED，Add、索引替换均为零。
- 同键已有未决意图时注入标签查询失败，仍报告 unknown，且不重复导入或替换索引。
