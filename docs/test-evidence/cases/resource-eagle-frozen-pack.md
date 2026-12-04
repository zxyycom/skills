### Case RESOURCE-EAGLE-FROZEN-PACK-001: 图包准备保留成员顺序及原件身份

Tests:
- `test:ee16e3b99fee4949fcca893f0f0cc922c718d545676dcc398ad03581cefb8a0f`

Tags:
- `resource-records`

Contract:
- 冻结图包保留确切成员、顺序及目标摘要；目标原件失配时不发布。

Proves:
- 从预置索引和两个合成原件准备图包计划，核对成员顺序、主文件与普通成员的目标引用和摘要；篡改主原件后同一请求无法准备，索引字节不变且不调用新增或替换。
