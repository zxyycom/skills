### Case IR-CONFIG-INVALID-WRITE-GUARD-001: 较晚有效配置不覆盖较早非法资源预算

Tests:
- `test:0c5e1b76a32a8bad335d3e3bfcbcff4906ca92f9fea7f756e58c4d9949752223`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 项目层配置须自身有效，不能依赖本地层有效值掩盖错误。

Proves:
- 合法项目预算被本地预算 1024 覆盖；仅将项目预算改为零后，加载返回指向项目文件的 `config-error`。
