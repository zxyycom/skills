### Case RESOURCE-EAGLE-REPLACE-SDK-SUBMISSION-001: 插件受理替换并保留在途写占用

Tests:
- `test:4590bdce9a1f7edc240c70c4afdd585cf368ea21de24b69d733d6b2d45e60bdc`
- `test:792d420dce6ac2ec89e5eab1adecf50939f3505423efe72410af21766f51fac0`

Tags:
- `resource-records`

Contract:
- 插件调用 `replaceFile()` 并取得异步结果后即可报告受理。写占用持续到 SDK 结束，跨会话保护同库同条目。进入 SDK 后的同步抛错属于未知，已受理调用的异步失败须提供去除凭据的会话诊断。

Proves:
- 在私有目录和真实回环连接中，合成 SDK Promise 悬挂时已收到 202 `submitted`，SDK 仅接到一次确切源路径。切库、停止并重开读写会话后，竞争替换被拒绝，同条目原件即使已有相同字节也返回 `BUSY`。
- 合成 SDK 可在新会话期间从原始候选路径读取字节。异步拒绝后控制器记录原库、条目和经脱敏的诊断，同条目可重新读取。
- 合成 SDK 在 `replaceFile()` 入口同步抛错时，真实回环回复 502 `unknown`，诊断保留 SDK 阶段与错误码，过滤换行和凭据。
