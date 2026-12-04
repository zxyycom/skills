### Case UPDATER-SELECTED-DISCOVERY-001: 选中 skill 身份校验不枚举无关包

Tests:
- `test:3ab5deb3959a9bdb64aa623cc77fda20c1f69c76d4c0f3bded3834d566b83e74`

Tags:
- `repository-tooling`

Contract:
- 选组发现校验所选普通目录与 SKILL.md 普通文件，不枚举无关损坏包，也不接受链接身份。

Proves:
- 隔离真实目录中 alpha 发现成功，无关 broken 缺 SKILL 不阻断；选中 broken 时报告其缺少 SKILL，目录 symlink 与 SKILL.md symlink 均拒绝。
