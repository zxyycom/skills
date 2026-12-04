### Case UPDATER-SELECTED-CLI-REJECTION-001: 不完整选集在首个适配器加载前拒绝

Tests:
- `test:06719697a9355768964745271b8ce6009c22fed384193452bf635367cd717de8`

Tags:
- `repository-tooling`

Contract:
- 生成 CLI 必须在加载任何领域适配器前验证完整所选集合，不能以其中部分有效成员继续。

Proves:
- 真实选组命令同时接收有效 skill 与未知名时，退出 1，标准输出为空，标准错误报告未知名，且没有适配器标记。同一夹具只选有效 skill 时能写出该标记，确认它确实能观察到适配器加载。
