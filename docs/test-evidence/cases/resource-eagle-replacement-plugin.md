### Case RESOURCE-EAGLE-REPLACEMENT-PLUGIN-001: 写授权、旧原件摘要与 SDK 回执

Tests:
- `test:2beea8daa094f6693ac840e79026399d20adfe714dc60e598704418391ad0e5b`

Tags:
- `resource-records`

Contract:
- 仅当次授权的同库读写会话可替换。明确 SDK 前拒绝与已调用后结果未知不同；稳定会话中严格 true 才确认。

Proves:
- 合成 SDK 与真实回环请求区分只读、撤销、取消和有效写授权。无摘要时即使旧原件路径不可读也可进入 SDK；有摘要时比较旧原件字节而非候选输入，失配、错库、越界源和无效条目不调用替换。测试不计数底层文件句柄或读流操作。
- false、undefined、非布尔真值和异常均返回 unknown，不把候选字节已保存误作 SDK 确认。异步查询期间切库不调用写 SDK；SDK 已进入后断连或切库不承诺回滚，跨代 busy 阻止第二次调用。
