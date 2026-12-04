### Case NATIVE-RECORD-MUTATION-FULL-SYNC-001: 决策预检零写与调查资源修订边界

Tests:
- `test:dd8167ee60e946904db658bf49899dae20f47daa6ae28a5676281d84a7688e27`
- `test:fed4491bac9a037ab05fa2c031fc29254b6127153d2342da02331fa7a2e69203`

Tags:
- `record-rust`

Contract:
- 预检不能代替正式发布；调查报告引用变化属于来源变化，同址资源字节更新不属于。

Proves:
- 决策坏索引预检不改原字节，实际同步提交后重试无变化。
- 调查报告链接改到另一现存文件时检查发现索引已旧；恢复链接后只改被链接字节，重同步保持索引原字节。
