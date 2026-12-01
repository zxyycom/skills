### Case INVESTIGATION-SHOW-IDENTITY-NAMESPACES-001: 调查正式与候选查阅选择各自的同名身份

Tests:
- `test:fa3968472f96739093981f2f8773e03decd68acdd6fab8588a72f0274a5ddace`

Tags:
- `investigation-report`

Contract:
- show 的正式详情和候选详情各自在其身份集合解析 selector。

Proves:
- 真实调查 CLI 在正式记录与候选使用相同 name 时，按模式返回不同身份，则不把两个集合误判成同一集合的歧义。
