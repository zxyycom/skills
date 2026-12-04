### Case RECORD-SET-RELATIONS-CLI-CLASSIFICATION-001: 无效批次不能写入合法首项

Tests:
- `test:ed550800195ab513425394ec298940cce32c7887539e8ea418d36af005a3e843`

Tags:
- `decision-records`

Contract:
- 批次请求静态无效时，即便前项合法，也必须在开始执行前拒绝。

Proves:
- 真实决策 CLI 的 `--apply` 收到合法 `new` 后跟带未知字段的 `rename`，返回退出 2 及指向第二项的 `invalid-request`，工作区没有创建 `docs`。
