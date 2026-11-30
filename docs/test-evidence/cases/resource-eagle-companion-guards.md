### Case RESOURCE-EAGLE-COMPANION-GUARDS-001: 背景服务独立绑定、撤销和禁止重放

Tests:
- `test:079e624f6a0bd02044411cbb2de1ef3ace206dd357576268891fa9ac9ec46a38`
- `test:b789317505aced3219c47b31dd8a466a52429546d7d72cb7cc783111ffc1e19c`

Tags:
- `resource-records`

Contract:
- 伴随服务只替换独立绑定的固定索引；不受理伪造目标、无效信封、过期或已认领的请求。SDK 尚未调用时撤销应阻止调用。

Proves:
- 独立的库与条目 ID 不被请求改绑；错库、错 ID、过期、旧摘要不匹配、新信封内摘要无效、生产请求私加缺源字段时，SDK 调用数为零，原件字节不变。成功后的作业撤去回执并恢复旧字节，观察到服务再次处理完该目录项后，仍无新 SDK 调用和新回执。
- 暂停 SDK 目标读取时撤下绑定，再恢复读取，回执为调用前拒绝，SDK 仍为零调用，原件字节不变。
