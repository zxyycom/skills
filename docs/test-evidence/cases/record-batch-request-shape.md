### Case RECORD-BATCH-REQUEST-SHAPE-001: 批请求不得隐式转换或忽略输入字段

Tests:
- `test:854770035236c148fd36136c46348eece18b49b664565050871a4950001b07f9`

Tags:
- `record-rust`

Contract:
- YAML 请求必须是单文档，字段名不重复，动作字段已声明且值与声明类型一致。

Proves:
- 决策请求解码拒绝重复键、第二文档、未知字段、数字形式的 rename.to，以及显式 null 的布尔确认；这些都是解码错误，不需要启动 CLI 或创建集合。
