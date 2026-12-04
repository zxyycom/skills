### Case INVESTIGATION-SELECTED-OLD-OWNER-REMNANTS-001: 选择同步拒绝仍存在的旧资源 owner

Tests:
- `test:b57fb8c86345ac03e9f0f5bd132527c69b17a5974afa552b5ed24e5d8866437f`

Tags:
- `investigation-report`

Contract:
- 删除已选报告时，如果旧资源 owner 目录仍在，不得将索引发布为已删除。

Proves:
- 移走报告后保留其 owner 目录，预检返回 `resource-owner-present`，已发布索引保持原字节。
