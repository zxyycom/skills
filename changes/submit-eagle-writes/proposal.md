# Proposal

让 Eagle 写入按调用者需要的结果返回。

## Why

固定副本请求等待 Eagle 刷新缩略图会耗尽客户端回执期限。批量展示和常规导入也承担了调用者未请求的写后验真。

## Outcome

CLI 在插件接手副本后报告已提交。调用者可独立确认快照、更新展示和验证原件。

## Scope

### Intended Change

调整 Windows 原件服务、资源 CLI、配套文档和发行输入。

### Resulting Impacts

保护在途候选、跨进程写互斥和导入回执，同时让查询结果与外部写入授权匹配。

## Success Criteria

一次请求即可提交。在途或未知时保留可回查的候选。展示仅在显式请求时写 Eagle。新导入取得条目 ID 即可登记。

## Affected Owners

`tools/record-cli/`、`skills/resource-records/`、决策与测试证据账本。
