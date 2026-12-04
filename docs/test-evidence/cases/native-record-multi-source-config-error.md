### Case NATIVE-RECORD-MULTI-SOURCE-CONFIG-ERROR-001: 非法默认多源配置不回退

Tests:
- `test:2d9f9d28033b7f6cd76c07f84624c7d5d5ea1dfe5cb9655a7a163e0d61830b0f`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 调查查询遇到已存在但非法的默认配置时不能回退单源。

Proves:
- 工作目录准备了单源回退索引，但非法的 `.investigation-report.json` 使真实 `show --json` 退出 1 并返回 `config-error`。
