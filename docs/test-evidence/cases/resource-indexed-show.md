### Case RESOURCE-INDEXED-SHOW-001: 缺少底层卡片时索引仍按全部筛选找到具体命中

Tests:
- `test:66ce520916c50852f94c78c97e9d157aebfb0ab555030c104f9d3a3b4688ae66`

Tags:
- `resource-records`

Contract:
- 资源发现从已发布索引读取，组合标签需全部匹配，搜索依据和确切版本要可消费。

Proves:
- 移除源卡后，组合筛选通过索引以文件名命中 `take@v1`；换成不匹配的一项标签时，即使文件名仍匹配也返回零结果。
