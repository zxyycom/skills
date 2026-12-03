### Case RESOURCE-SUCCESSOR-INDEX-DOWNGRADE-001: 历史固定项测试适配器拒绝 v2 降级

Tests:
- `test:38d5c5423bc11ffe71a9a114525f026f0a49657496073b2ba9372a8ab4393a3e`

Tags:
- `resource-records`

Contract:
- 历史固定项的替换适配器不允许以 v1 覆盖 v2；当前 CLI 的迁移维护入口只提供预演。

Proves:
- 在 `cfg(test)` 历史适配器中，以替身把 v1 试件升级成 v2，再尝试用 v1 覆盖：报告降级，替换调用不增加且固定修订不变。不证明现行 CLI 可以发布迁移。
