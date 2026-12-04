### Case NATIVE-RECORD-SOURCE-CAPTURE-001: 捕获来源时拒绝父路径和读取超限

Tests:
- `test:89813b9e1cb9ba0fd40ff077be8d960381971415abca1f131be7acc2cea5ecd7`

Tags:
- `record-rust`

Contract:
- 来源捕获只能读取工作区相对位置，并受文件和累计读取预算约束。

Proves:
- 私有文件探针拒绝父级路径；普通读取返回 `hello`，有界读取分别拒绝文件超限和累计预算超限。
