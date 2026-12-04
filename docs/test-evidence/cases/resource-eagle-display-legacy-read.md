### Case RESOURCE-EAGLE-DISPLAY-LEGACY-READ-001: 缺少历史展示计划时仍可读取和修名

Tests:
- `test:22f9d854a208eae26c9da782c45a486aef59f82fe435198ff154a2d3f75b2c61`

Tags:
- `resource-records`

Contract:
- 旧回执指向目标卡但缺少历史展示计划时，业务仍可读取，可以单独修名。

Proves:
- 从固定索引移除展示计划并保留指向目标卡的旧回执，仍可读到两条业务记录；修名使目标卡得到预期名称，只发一次 Web 更新且索引原字节不变。
