### Case RESOURCE-LINEAGE-CASE-001: 上游追溯保留输入顺序、冻结别名和未知终点

Tests:
- `test:ef6611c63a93826434029206bb5969662beb163166cc50ad8682edfc9635c581`

Tags:
- `resource-records`

Contract:
- 已登记输入应按顺序保留身份，图包别名解析到固定文件，未知终点不冒充登记对象。

Proves:
- 真实 Markdown CLI 追溯合成输出的 input/reference，核对两条带序号输入及其确切目标：图包别名仍在 evidence 中而目标解析到冻结文件；另有一个保留已知字面值的未知终点。
