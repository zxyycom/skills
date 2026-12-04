### Case DECISION-CLI-UNKNOWN-OPTION-001: Decision show 拒绝未知选项

Tests:
- `test:cebedb8196317cfadad8e950a286645f218e516d5ace621c08ae29ef811f9b74`

Tags:
- `decision-records`

Contract:
- Decision show 遇到未知选项时以参数错误退出；JSON 模式只产生一个 JSON 结果。

Proves:
- 真实 `decision-records show --json` 收到未知选项后退出 2，stdout 可整体解析为单个 JSON 对象，错误码为 `invalid-arguments`。
