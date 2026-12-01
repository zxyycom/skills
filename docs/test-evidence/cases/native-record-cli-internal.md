### Case NATIVE-RECORD-CLI-INTERNAL-001: CLI 解析及事务诊断映射

Tests:
- `test:158ed63b52014f947fe05764dfbafaa7bf3581021b61cc446644ca71c765151b`
- `test:354844ee5b7cae39c6ecf0ce00461c912e8b14070c1076b7483eef62d7a2953f`
- `test:b566f1566f893ec3a71a7fd95f9692fd1f6fbb9f15c4964df4ac5ac34168663e`

Tags:
- `record-rust`

Contract:
- 入口须正确解析参数并保留底层诊断。

Proves:
- 局部解析允许 show 的内联参数值、拒绝为布尔开关填值；batch 解析检查模式互斥与过期入口，保留的命令仍检查重复单值选项。
- 局部事务输出检查保留底层有序诊断。
