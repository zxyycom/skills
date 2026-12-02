### Case NATIVE-RECORD-CLI-INTERNAL-001: CLI 解析及事务诊断映射

Tests:
- `test:158ed63b52014f947fe05764dfbafaa7bf3581021b61cc446644ca71c765151b`
- `test:b566f1566f893ec3a71a7fd95f9692fd1f6fbb9f15c4964df4ac5ac34168663e`
- `test:ec75401ef9a34da88317126cdf88dba0f6066ac1dec6a3e8bbab290185a80f3c`

Tags:
- `record-rust`

Contract:
- 入口须正确解析参数并保留底层诊断。

Proves:
- 局部解析将 show 的内联 root 与 limit 值传入列表调用、拒绝为布尔开关填值；batch 解析保留内联请求文件路径并拒绝互斥模式，保留的命令仍检查重复单值选项。
- 局部事务输出检查保留底层有序诊断。
