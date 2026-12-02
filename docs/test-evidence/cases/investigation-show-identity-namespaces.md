### Case INVESTIGATION-SHOW-IDENTITY-NAMESPACES-001: 调查正式与候选查阅选择各自的同名身份

Tests:
- `test:fa3968472f96739093981f2f8773e03decd68acdd6fab8588a72f0274a5ddace`

Tags:
- `investigation-report`

Contract:
- show 的正式详情和候选详情各自在其身份集合解析 selector。

Proves:
- 真实调查 CLI 按同一个 name 查阅正式记录和候选，分别在 JSON 结果的 id 与 candidate.id 返回对应的不同 ID；两种普通输出也分别与其机器 envelope 的 result 相等。
