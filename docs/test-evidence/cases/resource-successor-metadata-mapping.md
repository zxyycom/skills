### Case RESOURCE-SUCCESSOR-METADATA-MAPPING-001: 后继与订正只接受具名元数据映射

Tests:
- `test:269b87fdba32a7ef574635cdca085192428a54f13aac026b438fd3541417aed7`
- `test:91577a9aba306a7a01a679a80f008f655bc869a04a6a7ff12ab1d6bf48908f88`
- `test:cf35f6dacbfc0ab6017665dc65d0bbd81563492db91094fe602fd45a3900fd78`
- `test:e6a09454f456a9b2204bdcfe6e0f68190a9d520c0ec11c8c3319e53db433d857`
- `test:fcfab2be851c2d558b2d43415eba7d3ee67c0d41056add6229acc7437fd47005`

Tags:
- `resource-records`

Contract:
- 后继 set 和按 id 或 ref 订正的 expected、set 只接受已知的具名字段；空列表是合法的新值，不等于 null。
- 静态、只读预览及带摘要应用对后继 set 执行相同的具名映射校验。

Proves:
- 分别以序列、标量、显式 null、字段值 null 和未知字段作为负例，核对拒绝位置；合法映射保留标题与标签，显式清空列表可解析。
- 向不存在的库传递数组形式的 set；三个 CLI 进程均报第一项的映射错误，目标目录始终未创建。
