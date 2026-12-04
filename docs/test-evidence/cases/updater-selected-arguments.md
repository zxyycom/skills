### Case UPDATER-SELECTED-ARGUMENTS-001: updater 选组仅支持只读检查

Tests:
- `test:3965b15d18e0084362ddc8711a071c06ae785690bde733b0d3f6e3d897d39321`

Tags:
- `repository-tooling`

Contract:
- 无选组时默认为全量检查，也可显式写入。选组仅用于检查，重复的 `--skill` 按首次出现的顺序去重。

Proves:
- 空参数解析为 `check`，`--write` 解析为 `write`。选择两个 skill 并重复第一个，只返回两个名称；越界路径、写入与选组混用、同时指定检查与写入均被拒绝。
