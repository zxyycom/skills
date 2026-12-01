### Case RESOURCE-SUCCESSOR-CLI-MAPPING-001: 三种命令模式都在绑定库前拒绝位置式元数据

Tests:
- `test:cf35f6dacbfc0ab6017665dc65d0bbd81563492db91094fe602fd45a3900fd78`

Tags:
- `resource-records`

Contract:
- 静态、只读预览及带摘要应用对后继 set 执行相同的具名映射校验。

Proves:
- 向不存在的库传递数组形式的 set；三个 CLI 进程均报第一项的映射错误，目标目录始终未创建。
