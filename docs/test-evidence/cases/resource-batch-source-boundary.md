### Case RESOURCE-BATCH-SOURCE-BOUNDARY-001: 登记源的路径边界与获准字节

Tests:
- `test:05c3dbe1b233f7bf5dbed96fca9439d127f9b0a0d5637e91be16bedbdb6f2c05`
- `test:1d9cbd09588e512b76a5328aa9b5971fe2226e0ce8bef8e2862911cf9eafa191`
- `test:228d1019fe588498027de2f57a4c83385c149838d287b01819cb3d0d71c1ba27`

Tags:
- `resource-records`

Contract:
- 静态预检与应用仅接受真实路径位于请求源边界内的普通、独立链接文件；应用交给适配器的是核对后的私有暂存原件。

Proves:
- 拒绝上级路径和硬链接，Unix 另查符号链接；同路径换成相同字节仍可暂存，改成不同字节则拒绝且无新增暂存文件；应用在源变化后仍交付已验暂存的内容、原文件名和摘要，结束后清理暂存。
