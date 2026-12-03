### Case RESOURCE-EAGLE-LOCAL-BODY-001: 离线索引和正文输入

Tests:
- `test:5388a9ed464b44a81bc7d5ec180dd17c67aa4443c1c484d5853517ad730fd8f5`
- `test:75a4eb1cb89a7da8aae1b633c4bf1f0e0fbc352c1933d1d24ed5ccc585e669a5`
- `test:8f4e6e6674b2024bc4f4885cd0583758dfd1b0baa8456bda9bcb74969f3b66f2`
- `test:d749965b23611f8fcf16edbe614e43b406dead4831a17568bbdb9ad659c1229b`

Tags:
- `resource-records`

Contract:
- Eagle 离线查询与纯元数据编辑以显式绑定的库外主 JSON 为准；正文内联和文件形式按实际文字解释，每个受影响的确切版本至多 1000 Unicode 码点。

Proves:
- 不存在物理 Eagle 库且固定副本配置无效时，show、trace 和订正仍使用本地 JSON；错逻辑库拒绝，revision 取原字节。
- UTF-8 正文文件与等价内联文字具有相同预览摘要和重放语义；相对链接原样保留，expected 错值拒绝，空串清空。
- 双填、越界、目录、硬链接和非法 UTF-8 均不改写主索引。
- 含 Markdown 符号、换行和非 BMP 字符的 1000 码点正文，inline 修当前版、`body_file` 修历史版，各按原文落盘；第一次修复不改另一份超长原文。离线预检列出两个超限 ref，已有超限正文阻止对该版只改标题，不阻止无关版本编辑。
- inline 和 `body_file` 各向版本订正提交 1001 码点时，都报告确切 ref、实际 1001 和上限 1000，分别检查主索引字节未变。另以两个带源 auto 登记组成整批：第二项正文超限时，两种输入都在媒体调用和登记键认领前拒绝整批，不保存第一项。这是版本正文规则，不是 Eagle 注释容量。
