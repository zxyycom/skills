### Case RESOURCE-EAGLE-TRIAL-LIFECYCLE-001: 试验插件防止并行替换且区分回执失败

Tests:
- `test:43d8a51b201b858747a6d35daf96cd8eb3deda5fc35d5878afe08625ef15cf85`

Tags:
- `resource-records`

Contract:
- 一次只处理一份替换请求。SDK 已调用而回执未能发布时，提示独立回读，不建议重试。
- SDK 抛错时，即使错误码不是字符串或读取时抛错，回执仍按拒绝处理。

Proves:
- Node VM 运行实际表单脚本。接收时钟稍慢时新请求仍可执行，超过 120 秒的请求与旧协议请求均在调用 SDK 前被拒绝。暂停第一次替换，再提交第二份有效请求：第二份未被认领，SDK 替身只调用一次。替身更新临时原件后，回执路径被占用；界面提示已调用 SDK、须回读、不要重试。
- SDK 替身分别抛出错误码为 Symbol、读取错误码即抛错的异常。两次各调用一次，都得到 `rejected` / `NO_CODE`；原件字节保持不变，界面没有误报为「未调用 SDK」。
