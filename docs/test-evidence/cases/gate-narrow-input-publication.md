### Case GATE-NARROW-PUBLICATION-001: 局部证明可复用不代表本轮可发布

Tests:
- `test:9e48a146476ee0a7af2da0c5b8e4871900b11e651466077781faf7a13557ab5e`

Tags:
- `repository-tooling`

Contract:
- 发布器比较起止工作区快照，即使变化未使某个局部检查的 receipt 失效也不得发布。

Proves:
- 准备计划后新增不属于 `generated-file` 输入的共享源码，发布返回 `workspace-drift`；重新采集后，该检查的已有证明仍可复用。
