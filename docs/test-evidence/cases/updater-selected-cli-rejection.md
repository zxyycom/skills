### Case UPDATER-SELECTED-CLI-REJECTION-001: 不完整选集在首个适配器加载前拒绝

Tests:
- `test:06719697a9355768964745271b8ce6009c22fed384193452bf635367cd717de8`

Tags:
- `repository-tooling`

Contract:
- 生成 CLI 必须在加载任何领域适配器前验证完整所选集合，不能以其中部分有效成员继续。

Proves:
- 真实选组命令依次接收有效领域 skill 与未知名。前者的适配器一经求值即写标记文件；命令退出 1、stdout 为空、stderr 报告未知名，标记文件不存在。
