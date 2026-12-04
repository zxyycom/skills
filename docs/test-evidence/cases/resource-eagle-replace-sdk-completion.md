### Case RESOURCE-EAGLE-REPLACE-SDK-COMPLETION-001: 插件确认兑现为 undefined 的单次替换

Tests:
- `test:9bf27a29917e8fcf0bf847b21f463234f2360e88458645944dbaae16c64cde87`

Tags:
- `resource-records`

Contract:
- 有效读写会话中的 `replaceFile()` 正常兑现为 `undefined` 时，插件应确认本次替换。

Proves:
- 插件通过真实回环收到替换请求，使用合成 SDK 和模拟的文件准备结果。替换方法收到一次预期源路径的调用，其 Promise 兑现为 `undefined` 后，HTTP 回执为 200 `applied`。
