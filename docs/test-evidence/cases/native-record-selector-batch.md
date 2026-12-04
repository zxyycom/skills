### Case NATIVE-RECORD-SELECTOR-BATCH-001: 批量选择不猜测同名记录并报告别名重复

Tests:
- `test:eca3f6ff79e82762801296cb35e9106ab97d80445d1c4c08d3edc2400bd56272`

Tags:
- `record-rust`

Contract:
- 批量选择不可猜测同名对象或用另一日期的同名记录替换指定 ID；多个输入别名指向同一 ID 时仍应报告重复。

Proves:
- 调查批量选择提供缺失、列出两个完整 ID 的歧义、别名重复三类诊断；当基线仅有异日期同名记录时，选择结果仍保留请求的完整 ID，不回退到已有记录。
