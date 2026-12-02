### Case INVESTIGATION-TRACE-SELECTOR-RECOVERY-001: 调查追溯找不到选择器时提供可用入口

Tests:
- `test:8a41b7470a7e30dcd63bb14599d1dfbf027f092e129a1c2c9f9c7fc07b1da52f`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 调查追溯无法解析正式选择器时，机器诊断须标明失败类别和输入，并指向可用的正式查阅入口。

Proves:
- 已有正式索引、但给出不存在的 selector 时，真实 trace 子进程以非零状态结束，JSON stdout 的错误类别为 selector-not-found、字段为 selector、消息含给定输入，并建议用 show 查阅。
