### Case INVESTIGATION-DISCARD-GIT-001: 调查删除计划要求历史确认

Tests:
- `test:8a884f3dd1b301d3859f85fb1080bd595a8f8476648854f1111291159ab846eb`

Tags:
- `investigation-report`

Contract:
- 已有历史标记的调查目标在未确认时不得生成删除计划。

Proves:
- 计划单元使用 `History::Recorded` 输入对照确认前后：未确认返回 `RecordedDeletionNotConfirmed`，确认后可生成计划。
