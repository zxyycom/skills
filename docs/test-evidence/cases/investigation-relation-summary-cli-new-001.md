### Case INVESTIGATION-RELATION-SUMMARY-CLI-NEW-001: CLI new 为目标绑定 Unicode 摘要

Tests:
- `test:020c1990c3c7666c42bd2c83a8e2acf04595cd21434aed4a6215671def595249`
- `test:7c4bc6dda3edbd12bf613e1c281f1f6b6cdad101bc8a5306eea65e40b22aa04d`
- `test:9d2f1b4a01893e829832bf167dcc05efe07e0d68e9ef08fbcae09e3e758b48c7`
- `test:f754be834cb65b05e14d5fe9f01e5dc01c2258895b6d098d0d7d0cec7642c443`

Tags:
- `investigation-report`

Contract:
- 调查 new action 可为证据关系直接填写目标和摘要；摘要清理空白后须单行且不超过 40 个 Unicode 码点。

Proves:
- 真实 batch 将 40 个非 BMP 码点的摘要写入候选；41 个码点时失败且未创建候选。
- 真实 batch 保留同一关系的目标及值中的等号；全空白摘要省略，边缘换行被裁剪，内部换行作为静态输入错误被拒绝。
- 找不到关系目标时应用项报告 relation-target，新候选不出现，已有候选字节与目录项保持。
