### Case RESOURCE-SUCCESSOR-INDEX-DOWNGRADE-001: CLI 在交付固定索引替换前拒绝 v2 降级

Tests:
- `test:38d5c5423bc11ffe71a9a114525f026f0a49657496073b2ba9372a8ab4393a3e`

Tags:
- `resource-records`

Contract:
- 新版 CLI 可以将固定索引从 v1 升至 v2，但不能用 v1 覆盖当前 v2。单向插件不负责识别业务 schema。

Proves:
- 将 v1 经 CLI 发布为 v2，独立重开核对内容和提交摘要；以确切 v2 修订尝试发布旧结构时返回降级错误，没有待提交摘要，替换总数仍为一，固定修订不变。
