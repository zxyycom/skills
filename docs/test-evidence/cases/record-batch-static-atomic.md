### Case RECORD-BATCH-STATIC-ATOMIC-001: 无效晚项使整批拒绝且前项不写

Tests:
- `test:ed550800195ab513425394ec298940cce32c7887539e8ea418d36af005a3e843`

Tags:
- `record-rust`

Contract:
- batch --apply 先静态核对整个请求；字段及不依赖集合的输入错误须在首项写入之前拒绝。

Proves:
- 两域真实 CLI 拒绝排在有效 new 后的未知字段、错域及省略 relations，并定位到第 2 项；多文档同样在写前拒绝。
- 决策晚项的短标题、调查晚项的多行或含制表符标题、含回车的问题和超过 40 码点的摘要报告 invalid-request、退出 2 且均不创建领域目录。
