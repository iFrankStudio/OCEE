# B39f.10 连续交易与边际成本

## 10a 一笔交易的可核验定义

基线 625a4b3。单个 FIFO 世界内安装一次，无宿主中途动作。每笔从获取报价至写入结算，累加所有 ReadMetered 的动作和 VM 扣费，以及写收据两项扣费。写入后的账本整理属于下一笔报价前的 VM 扣费，末次收尾单列。VM 导出逐单支出和实收，逐项对照外部动作账本、余额、快照和逐 tick 重放。若存在无动作的中间扣费或超出单字节的读费用，必须先解决再解释。

初始 3000 A，128 tick，种子 129，每单真实入账 300 A。相同目标，16/64 行，验证费 8/120。首单查表 S，第二单验证，命中 H，未命中 M 再查表。此后按两路最近一次实付总费选择，平手查表。另强制全查或每次验证作对照。先跑 6 单。预测小表和高价压低验证价值。这里比较两路实际发生的整单费用，未观察的同时反事实不由宿主提供。

## 10b 摊销和实际部署成本

10a 的同图 Search 也记账。增加精简的固定直接查表 Lean，不取计费字段、不带验证路径、无账本。比较 1/2/4/8/12/20 单，64 行验证费 8。每次一笔重装对照用相同价格和目标、全新世界重复实际执行，各次都支付安装费；不延续经验。比较账本策略的批量总费和逐单重装总费，另以批量 Lean 测学习的实际回本点。累计扣费都含收尾，最长 127 tick，单笔 300 A，不能把重装比较的全部差额归于学习。

## 10c 只核算分支扣费

同 10b 增加 Marginal。只在验证与全表读取时从收据累计动作费及发起该动作的 VM 费，失配时两者都计。读取报价和写入处理都不算入估计。仅保留两路上次支出，退出时打包返回，与独立逐单追踪比对。该估计漏掉处理返回值到提交的差异，必须用含全部成本的实付比较核验。64 行、验证费 8 下测 1 至 20 单全部长度，比较轻量查表的首次回本和其后符号。再用 16/64 行、低高价、连续失败复核误判。

## 10d 核算读后计算

同 10c 增加 Settled，将提交收据中的 vm_gas_charged 计入路线成本。报价不随路线变化，写入动作按相同长度结算，均在外部单独核对。比较 Marginal、Settled、完整 Ledger、Lean，64 行、12 单稳定任务，价格 8/40/80/120。预期中价时前者错误停止，完整路线仍验证；核对修正代价是否被实收覆盖。

## 10e 重用已结算的命中成本

固定费率且同样长度的订单。新增 Cached，首次命中从写回收据学习，连续命中复用原值；未命中走查表分支，强制重新结算；直接查表仍逐次更新。预测在 40 A 时能提前回本，变化后可能困在旧经验中。对照 10d，测 8/40/80/120 各 12 和 20 单。另在 20 单中第 4 单目标变一次，8/40 分别与 Settled 和 Lean 比较。审计缓存和实际支出是否一致，不跨费率复用。

## 10f 用已付费的查表结果解除停买

新增 Recover。若验证失配则保留失配标记，之后直接查表发现相邻值重复时清除旧验证估价，允许下一单重新试买一次。高价命中导致停买时没有标记。比较 20 单 64 行稳定、第四单单次变化、前六单连续变化后稳定、每隔三单变化共五次，验证价 8/40；高价 120 额外检验稳定时不强制再买。与 Cached 的路径、全费比较，核验是否因刚恢复即变动而反复吃亏。

## 10g 排除单纯复用的收益

同 10f 增加无账本固定验证 BareVerify，冷启动查表、后续总付费核验，未命中仍查表。用精简直接查表和固定验证组成两个实际部署对照。64 行、20 单、稳定与每三单变化共五次，在 8/40/120 三个费率盲配对。比较 Recover、Cached 和两种精简程序的全费。给六种环境相同权重，仅衡量此小面板的平均费用与最坏额外支出。判断是否存在净学习优势。

## 10h 一次校准

同 10g 六环境。新增 Calibrate，以首单写入时虚拟机扣费近似可避免计算费，第二单实际验证价若不低于它则永久停买。两者分别从写入收据和验证收据读取。校准后固定选择，不再解析写入 JSON。这个代理量忽略动作费差、验证计算和失配，不能视为整单成本。比较六组均值及最大差额，再用 16 行与临界报价检验偏差。目标是量化少记账牺牲了哪些判断。

## 10i 冻结后的跨条件复验

冻结 10h。16 单，16/64 行，费率 16/64/112，目标分别在第 5 单变化一次或前 6 单连续变化。12 组各自跑 Lean、BareVerify、Calibrate。除总费、平均支出和最大额外支出，单列大小表分层。预期大表收益较好，小表高估复用价值。所有选择只依赖已发生的交易。样本为人工构造的压力测试。

## 10j 保留探索成本的消融

在 10i 的 12 组中增加两份 Calibrate 同图对照。首单都查表、第二单都验证。之后分别将实付验证价格信号替换为 1（继续购买）或将实测写入 VM 成本信号替换为 1（停止购买）。同样解析两类收据，通过切换寄存器而非删指令干预。逐组核验序列化程序长度、安装费及首两单支出完全相同。与两种固定选择比较全费的平均和最坏差额。若账本决策有效但程序过贵，应在此对照中获益。

## 10k 真实净回本与持续亏损

将实际买方支付从 300 A 下调到每单 120 A，初始预算仍 3000 A。用稳定 64 行、低价 8、中价 40，批长 4/8/12/16/20/24；比较 Lean、BareVerify、Calibrate、Marginal 和全账本 Ledger。每个配置重新预存 n×120 A，验收每单真实转账与最终余额。记录首次实测非负净收益及最后一单增量；不以查表节省替代盈利。高成本持续亏损的单据也保留。买方最高 24 单，若未回本不外推。

## 10l 回本边界和一次突变

据 10k 已观察区间内的相邻订单费用，锁定预测：8 A 下 BareVerify、Calibrate、Marginal 首次回本分别为第 7/10/14 单，40 A 下 BareVerify 第 20 单。分别运行前一长度和预测长度，断言净额跨过零；再让第 4 单变一次，在预测长度和 24 单复查。支付仍为 120 A。回归运行所有本模块实验，包含上述边界、首次估价、失配更新、价格消融和转账守恒，检查原始日志可复算。

## 复跑与核算

在仓库根目录用 PowerShell 执行。10l 的九个实验分别检查计费完整性、重装摊销、压缩、读后计算、复用、失配恢复、固定策略、跨条件决策与实际盈利。仅运行实验模块，不触发远端工作流。

```powershell
$env:RUST_MIN_STACK='16777216'
New-Item -ItemType Directory -Force experiments/E001/local | Out-Null
cargo test --offline --locked -p ocee-world-kernel --lib b39_ledger -- --nocapture --test-threads=3 --skip ledger_recheck *> experiments/E001/local/B39-10l.log
if($LASTEXITCODE -ne 0){throw 'Ledger regression failed'}
$log='experiments/E001/local/B39-10l.log'
$summary=foreach($line in Get-Content $log){
    if($line -notmatch '^LEDGER '){continue}
    $fields=[ordered]@{}
    foreach($pair in [regex]::Matches($line,'(\w+)=(\[[^\]]+\]|\S+)')){
        $fields[$pair.Groups[1].Value]=$pair.Groups[2].Value
    }
    $debits=@($fields.costs.Trim('[]').Split(',') | ForEach-Object {[int]$_})
    if($debits.Count -ne [int]$fields.n -or $fields.path.Length -ne $debits.Count){throw 'Length mismatch'}
    $cost=[int]$fields.setup+($debits | Measure-Object -Sum).Sum+[int]$fields.tail
    if($cost -ne [int]$fields.total){throw 'Debit mismatch'}
    $fields['credited']=[int]$fields.price*$debits.Count
    $fields['net']=$fields.credited-$cost
    [pscustomobject]$fields
}
if($summary.Count -ne 334 -or ($summary | Measure-Object n -Sum).Sum -ne 4499){throw 'Missing batches'}
$summary | Sort-Object price,policy,rows,fee,n,path | Export-Csv experiments/E001/local/B39-10l.csv -NoTypeInformation -Encoding utf8
Select-String '^(BOUNDARY|CONTROL|MATCHED|TRANSFER|test result)' $log | ForEach-Object {$_.Line}
```

路径 S 为直接查表，H 为验证后命中，M 为验证失配后查表。每行是一次世界运行，会有相同配置的重复对照。并行日志行的先后不表示分组。CONTROL 按 Lean、BareVerify、Cached、Recover、Calibrate 排列，TRANSFER 按 Lean、BareVerify、Calibrate，MATCHED 按 Matched、Commit、Quit。BOUNDARY 的 before 和 at 是相邻批长的稳定净额，changed 与 end 为第四单发生变化时的对应批长和 24 单净额。

总费包含安装 setup、逐单 costs、退出 tail。direct 和 checked 是审计器给不同策略保留的参考数；全账本从 VM 返回每单支出与收款，压缩策略只返回两路估值。固定策略和校准策略由行动路径检验，不把审计器解读当成个体可见信息。当前买方固定单价、固定验证费、相同标签、行数不变，结果不代表个体已经能预知未来价格或任务量。

## 10m 压缩账本的失配恢复

复用 10f 失配标记与相邻重复信号，但只记录 10c 的两路读费，比较 Recheck 与 Marginal。买方每单支付 120 A，64 行验证费 8，24 单稳定、第四单改变一次和周期变化。预期一次变化回本改善，周期变化仍可能亏损。补测第四单变化后 BareVerify 第 8/9 单、Calibrate 第 12/13 单是否跨零。沿用 10l 九项的独立复算口径，新增测试单独记录。

## 10n 变化位置穷举

保持 10m 的 24 单、付款 120、验证费 8。对第 2 至 24 单的每个位置逐一安排唯一变化，比较 Marginal 和 Recheck 实际净收益及恢复是否回本。预计接近末尾时额外恢复程序来不及收回成本。核对末单失配和倒数第二单失配。位置等权仅用于敏感性分析。分别复跑 10l 主组、10m/n 联合组，按原生世界数核对覆盖。

复跑 10m/n 用上面的栈设置与目录。使用单独日志避免把重复的第 4 单条件混入 10l 的核算。

```powershell
cargo test --offline --locked -p ocee-world-kernel --lib ledger_recheck -- --nocapture *> experiments/E001/local/B39-10n.log
if($LASTEXITCODE -ne 0){throw 'Recovery regression failed'}
$log='experiments/E001/local/B39-10n.log'
$timing=foreach($line in Get-Content $log){
    if($line -match '^TIMING position=(\d+) old=(-?\d+) new=(-?\d+)'){
        [pscustomobject]@{position=[int]$Matches[1]; marginal=[int]$Matches[2]; recheck=[int]$Matches[3]; gain=[int]$Matches[3]-[int]$Matches[2]}
    }
}
if(($timing.position -join ',') -ne ((2..24) -join ',')){throw 'Incomplete timing sweep'}
$timing | Export-Csv experiments/E001/local/B39-10n-timing.csv -NoTypeInformation -Encoding utf8
$timing | Format-Table
```

## 成本口径速查

| 策略 | 个体实际采用的历史 | 主要限制 |
| --- | --- | --- |
| Lean / BareVerify | 直接查表 / 保留上一答案并始终验证 | 无学习，适合比较真实部署费用 |
| Ledger | 报价至结算的所有动作与计算费，保留实际收入 | 记账与长日志的成本延续到下一单 |
| Marginal / Recheck | 两路读收据的实际扣费，后者可在失配后复购 | 未计读后计算 |
| Settled / Cached / Recover | 再计提交动作的 VM 成本，后两组会复用命中支出 | 缓存适用于本实验的固定费率与固定尺寸 |
| Calibrate | 首单提交的 VM 扣费和实付验证费 | 代理估值忽略失配风险，初次验证后费率固定 |

回本有两种不同含义。10c 在相同付款下与 Lean 比较总支出，测出何时抵消相对部署成本。10k 起从买方真实转账扣除全部费用，检查批末余额能否达到启动余额。所有批次以完整资金启动，未证明更低预算也能完成首笔交易。

## 10o 变化概率门槛

只用 10m 稳定场景和 10n 的 23 个单变场景。令 p 为整个 24 单批次恰有一次变化的概率，其余批次稳定。给定变化，分别在全部位置、早段 2–12、晚段 13–24、末三单内等权。计算恢复相对压缩账本的平均增益，并求期望增益过零的 p。用 p=0、0.1、0.2、0.5、1 检查符号。此为离线决策分析，不计为新增原生轨迹，也不把概率交给个体。

在 10n 的脚本之后运行，沿用同一日志与已核验时点表。若稳定时损失 L、发生一次变化时平均获益 G，恢复策略的期望增益为 pG−(1−p)L。G 为正时门槛为 L/(L+G)，否则两种情形都不占优。

```powershell
$stable=Select-String '^RECHECK pattern=stable old=(-?\d+) new=(-?\d+)' $log
if($stable.Count -ne 1){throw 'Expected one stable batch pair'}
$loss=[int]$stable.Matches[0].Groups[1].Value-[int]$stable.Matches[0].Groups[2].Value
if($loss -le 0){throw 'Re-evaluate baseline'}
$grid=foreach($band in @(@(2,24),@(2,12),@(13,24),@(22,24))){
    $part=@($timing | Where-Object {$_.position -ge $band[0] -and $_.position -le $band[1]})
    $gain=($part | Measure-Object gain -Average).Average
    $threshold=if($gain -gt 0){$loss/($loss+$gain)}else{'none'}
    foreach($prob in 0,0.1,0.2,0.5,1){
        $delta=$prob*$gain-(1-$prob)*$loss
        if(($delta -gt 0) -ne ($gain -gt 0 -and $prob -gt $threshold)){throw 'Sign mismatch'}
        [pscustomobject]@{positions=$band -join '-';gain=$gain;threshold=$threshold;p=$prob;delta=$delta}
    }
}
$grid | Export-Csv experiments/E001/local/B39-10o.csv -NoTypeInformation -Encoding utf8
$grid | Format-Table
```

| 条件变化位置 | 发生变化时平均增益 A | 批次变化概率盈亏平衡点 |
| --- | ---: | ---: |
| 2–24 | 680.57 | 11.33% |
| 2–12 | 1139.00 | 7.10% |
| 13–24 | 260.33 | 25.05% |
| 22–24 | −65.67 | 无 |

同一个 20% 的批次变化概率，早段等权可多得 158.20 A，晚段等权则少得 17.53 A。时间分布是额外假设。这个门槛只比较 Marginal 和 Recheck，不能据此推断胜过始终验证。周期变化、重复变化和浮动报价不符合此模型。
