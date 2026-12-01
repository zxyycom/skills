### Case INVESTIGATION-RELATION-TRANSACTION-PARSE-001: 调查关系替换拒绝省略来源的 relations

Tests:
- `test:ed550800195ab513425394ec298940cce32c7887539e8ea418d36af005a3e843`

Tags:
- `investigation-report`

Contract:
- set-relations 每个来源必须显式给出 relations，省略不等同于清空。

Proves:
- 在有效 new 后放仅有 selector 的 set-relations，真实调查 batch --apply 以参数错误拒绝整个请求，未创建前项领域目录。
