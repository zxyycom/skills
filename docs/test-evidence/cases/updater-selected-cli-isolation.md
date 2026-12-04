### Case UPDATER-SELECTED-CLI-ISOLATION-001: 选组检查区分无关包损坏与所选源码变化

Tests:
- `test:f25e9435e085dd9e7e00bac84383c4269ce59a5cb0f4ae3a63cf0bbd4b607e94`

Tags:
- `repository-tooling`

Contract:
- `check:skill-updaters --skill` 只读核对所选 skill 的生成物。无关包损坏不应阻断；所选依赖与生成物不一致时应报告差异。

Proves:
- 生成一个 skill 的运行时后，添加缺少 `SKILL.md` 的无关包，选组命令仍退出 0。
- 改写所选运行时依赖的共享源码，同一命令退出 1，标准输出为空，标准错误指出受影响的生成文件；该文件字节保持不变。
