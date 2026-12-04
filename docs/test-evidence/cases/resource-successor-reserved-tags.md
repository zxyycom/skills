### Case RESOURCE-SUCCESSOR-RESERVED-TAGS-001: 本地登记拒绝冒充登记标记的标签

Tests:
- `test:1a601eb92117c5662c5977be91d958162a885af294675944796d6f8061f791a5`

Tags:
- `resource-records`

Contract:
- 用户标签不能冒充原件验真所用的 Eagle 登记标记；大小写变体也不允许。

Proves:
- 有真实库外源文件的自动登记带大写 `RR-REGISTRATION-` 前缀标签时，现行本地批次报告该项未应用、原因是保留标签；未接入媒体、未留下未决认领，主 JSON 原字节不变。
