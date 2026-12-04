### Case NATIVE-RECORD-GIT-STAGE-INDEX-001: 局部 stage 以 pending 为基线并验证所选投影

Tests:
- `test:377f869a34af709f3f1366295acf1d3e0190cb773fe725973ce69f242045e849`
- `test:ad80a980fbde7c0523cea1c3a7675872792c22f11d398027249a3c8b0b60bc8a`
- `test:f33c933c17e5acde3da6af37c9c3527783cd4d574dad9ba15d7bc4d4d59a9150`
- `test:f4ff48ad89f95e41a332cbdf37d6245e3d75a6dbf722c0374c8706a6796fb3ee`
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `record-rust`

Contract:
- 选择性暂存保留未选的发布事实，拒绝不可用的基线、过时来源或错误选择。

Proves:
- 真实 Git 的调查 stage 保留未选 pending 投影；独立合成投影探针对照所选增删、集合变化和待提交索引删除。
- 独立探针核对选择回退/重复，以及工作区选中决策来源身份不符和投影过期的拒绝。
