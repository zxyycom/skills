### Case NATIVE-RECORD-AUTHOR-CREATE-001: 决策候选新建不覆盖已有来源

Tests:
- `test:bbc0bb0002ae0f36e5116dc64f2c5952124cb70d96d1d636dc31cd72af350c4e`

Tags:
- `record-rust`

Contract:
- 同名候选已存在时，新建不得再次提交或覆盖其内容。

Proves:
- 私有决策 `NewOperation` 在临时目录第一次提交后写出 `status: candidate`；第二次同名创建失败，未提交且旧文件字节不变。
