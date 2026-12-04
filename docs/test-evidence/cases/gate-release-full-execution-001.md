### Case GATE-RELEASE-FULL-EXECUTION-001: 发布与 CI 不按增量收据省略检查

Tests:
- `test:4576387f82bd117c6c48a19b7333fd21c998cd404b83041740624f24b0930aca`
- `test:dd17c56677c0c68b886ea9d17293b82f4ed29e68b5e7440985befdaa6f187165`

Tags:
- `repository-tooling`

Contract:
- CI 与发布运行由各自的完整定义选择检查。发布模式绕过增量快照与收据；`cold` 不缩小发布范围。

Proves:
- 注入一份可复用全部检查的增量计划后，CI、显式发布及兼容的 `full` 入口仍按各自模式生成定义，没有按工具缩小范围。在这些定义下运行 Markdown lint，违规文档实际触发失败。
- 发布计划选中当前发布定义中的全部检查，输入快照为 `null`，探测器未被调用，发布收据返回 `not-incremental`。
