### Case UPDATER-SELECTED-CLI-ISOLATION-001: 真实生成 CLI 隔离无关损坏但阻断所选漂移

Tests:
- `test:f25e9435e085dd9e7e00bac84383c4269ce59a5cb0f4ae3a63cf0bbd4b607e94`

Tags:
- `repository-tooling`

Contract:
- 公开 check:skill-updaters --skill 在实际读取之前收窄输入，只读检查所选 skill 的完整 runtime；无关损坏不得阻断，所选或共同依赖漂移必须阻断。

Proves:
- 在隔离 fixture 用真实生成 CLI 初始化单个 skill 的 runtime；另一个目录缺少 SKILL.md 时，公开命令只检查所选 skill 并退出 0。
- 修改 selected runtime 的 shared 源后，同一公开命令退出 1、stdout 为空、stderr 定位所选生成物，且该生成文件字节保持不变。
