### Case RESOURCE-SUCCESSOR-METADATA-MAPPING-001: 资源后继与确切订正的具名元数据输入

Tests:
- `test:269b87fdba32a7ef574635cdca085192428a54f13aac026b438fd3541417aed7`
- `test:e6a09454f456a9b2204bdcfe6e0f68190a9d520c0ec11c8c3319e53db433d857`
- `test:fcfab2be851c2d558b2d43415eba7d3ee67c0d41056add6229acc7437fd47005`

Tags:
- `resource-records`

Contract:
- 元数据输入使用具名字段；显式空列表是合法值，显式 null 不能冒充有效输入。

Proves:
- 后继 `set` 接受标题与空标签列表的具名映射，拒绝位置数组；确切订正的 `set: null` 与标题字段为 null 分别返回本操作的参数错误。
