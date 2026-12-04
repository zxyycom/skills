### Case RESOURCE-EAGLE-MEMBER-EDGES-001: 读取拒绝与冻结别名终点冲突的成员边

Tests:
- `test:7644af357227a8a3fd80408b3c267aa9a3e6260c6897fd05fdce4da082776129`

Tags:
- `resource-records`

Contract:
- 读取固定索引时，显式成员边不得与冻结别名的确切原件矛盾；分隔符可等价，但整版与主文件不可互换。

Proves:
- 与正确显式边并存的冲突边，在指向整版、另一主文件或外部终点时均使 `trace` 拒绝；错误点明冻结别名及要求的确切端点，不创建缓存。
