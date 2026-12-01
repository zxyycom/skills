### Case RESOURCE-SUCCESSOR-YAML-001: 登记请求保留操作身份与原件约束

Tests:
- `test:af03aff1222e86566c0c5256ac78d13ea170fd90a1952171b1d739bb675a06fc`

Tags:
- `resource-records`

Contract:
- 公开 YAML 区分首次领号、后继和确切订正，不能用内部变体或含混字段绕过校验。

Proves:
- 解析合法变体，检查省略字段与空列表的区别；混用目标、非法编号、缺少必要原件、显式 null 和未知字段均被拒绝。
