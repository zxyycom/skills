### Case NATIVE-RECORD-CLI-CONTRACT-001: CLI 的参数错误、帮助及改名计划输出

Tests:
- `test:9be6cc566c92e613ead2184d12dafdfe71937c7f4895986be1240c2526362369`
- `test:a4c9415a9115b8c5c338c5fc503d9434af7fb65e0c7b64db549a07ce57f021e9`
- `test:cebedb8196317cfadad8e950a286645f218e516d5ace621c08ae29ef811f9b74`
- `test:e656241634daf66773ab7982314be16fee9c55ac0d0d32cb13a8f13123916958`

Tags:
- `record-rust`

Contract:
- CLI 帮助无需加载集合；参数错误和事务失败须准确呈现状态及可用结果。

Proves:
- 真实决策 `show --json` 拒绝未知选项，stdout 是单个 `invalid-arguments` JSON 对象，退出 2；调查 `help show` 在空工作目录退出 0 且 stdout 非空。
- Unix 真实调查进程遇到 `show --json` 前的非 Unicode 内联 `--root`，仍将错误归属 `show` 并以结构化 JSON 返回退出 2。
- 决策批处理改名未完成准备时没有 `plannedIdentity`；完成准备后的文件写失败带计划，但不带实际 `oldId` 或 `verification`。
