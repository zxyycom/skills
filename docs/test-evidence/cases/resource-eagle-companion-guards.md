### Case RESOURCE-EAGLE-COMPANION-GUARDS-001: 背景服务独立绑定、撤销和禁止重放

Tests:
- `test:079e624f6a0bd02044411cbb2de1ef3ace206dd357576268891fa9ac9ec46a38`
- `test:b789317505aced3219c47b31dd8a466a52429546d7d72cb7cc783111ffc1e19c`

Tags:
- `resource-records`

Contract:
- 伴随服务只替换独立绑定的固定索引；不受理伪造目标、无效信封、过期或已认领的请求。SDK 尚未调用时撤销应阻止调用。

Proves:
- 在私有夹具中直接执行插件处理函数。错库或条目、未知字段、错误前版或候选摘要、候选归属不符及过期请求均不调用 SDK；成功后恢复原字节、再次交付同一请求，也不会第二次调用。
- 暂停目标读取后分别撤销启用、移除请求或切换活动库，再恢复时均未调用 SDK，原索引字节不变。
