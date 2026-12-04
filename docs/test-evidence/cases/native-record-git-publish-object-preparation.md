### Case NATIVE-RECORD-GIT-PREPARE-OBJECTS-001: Git 选定准备保留未选暂存与内容身份

Tests:
- `test:f334dd45a10564b3025c1113d9da525dd6d46d5a469240b9ec775c05b94691a4`

Tags:
- `record-rust`

Contract:
- 只有所选暂存对象可以更新；相同内容的两条路径应绑定相同 OID。

Proves:
- 真实私有仓一次写入足以触发并行准备的批次，回读各所选 blob 的字节和模式、相同内容 OID，以及未选 `keep` 的暂存项。
