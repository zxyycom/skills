### Case RESOURCE-BATCH-CONFIRM-REFUSAL-001: 确认拒绝不充分或错绑的证据

Tests:
- `test:1b258ed01920cb23ef33c8ea1c26080233ac197c835ae6d64d833a5755751d2f`
- `test:e65f6c1aef24d15c30e3adf95635e3ec2420486d0f076ed480231c959195fb73`

Tags:
- `resource-records`

Contract:
- 确认值绑定原日志、操作及新鲜证据；错值、证据漂移、错绑定、锁、损坏或未停定日志不能追加或开放写入。

Proves:
- 真实日志夹具分别核对缺证、错摘要、已换修订、离线、错目录、错误操作及锁拒绝；损坏后缀及篡改已确认前缀仍阻断，不开始适配器写入。
