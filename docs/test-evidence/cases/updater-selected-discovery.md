### Case UPDATER-SELECTED-DISCOVERY-001: 按所选 skill 的目录和入口文件判定包身份

Tests:
- `test:3ab5deb3959a9bdb64aa623cc77fda20c1f69c76d4c0f3bded3834d566b83e74`

Tags:
- `repository-tooling`

Contract:
- 所选包须有普通目录和普通 `SKILL.md` 文件。其他包的损坏不影响该包的发现。

Proves:
- 同一临时工作区里，选择完整的 `alpha` 成功，改选缺少 `SKILL.md` 的 `broken` 则报告入口缺失。选择链接目录，或将所选的 `SKILL.md` 换成链接，分别报告对应的身份错误。
