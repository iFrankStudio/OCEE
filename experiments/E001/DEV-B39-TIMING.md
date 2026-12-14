# B39f.11 跨批次学习恢复价值

## 11a 可审计的交接

基线 9868bbc。沿用 10n，24 单，64 行，验证 8 A，实收每单 120 A，启动 3000 A，种子 129，单批最多一次变化。个体可选择 Marginal 或 Recheck。首批从 Marginal 开始，后续严格按前批 VM 返回的选择位安装。宿主按原字节带入返回的时点历史，不读取下一批内容来选择程序。仍为宿主安装与搬运，余额和执行帧不延续。程序安装、历史写入、读取与计时均计费。返回值与上轮一样使用原生 last_return，不另设导出交易。

VM 在第一次已付验证失配时置位，每次结算累加该位。k 为从失配到批末的单数（含失配），稳定为 0。用 10n 的实测净增益，按 10 A 四舍五入，加 10 避免负字节。未变化 −87 A，末单 −88 A，其余为 77k−247 A。最近两批平均增益为正才启用恢复，缺失样本按稳定补齐。记忆存最近两次 k 和下批选择位。变化时点来自 VM 计数，不能靠 nonce 或版本号解码。宿主独立核验原始时点、选择、费用、入账、逐 tick 重放和最终快照。先测早变、晚变、稳定混合链及冷启，检查新成本是否改变决策边界。

## 11b 反转、等开销对照与部署成本

相同预算，变化位置 4 和 23 各连续四批，以两种先后顺序运行，变化频率始终为一次。额外用历史零初始化的学习图强制两种首批选择，取得四个位置与策略组合的实付，逐次断言携带历史后的相同选择费用一致。用原生 10n 两种精简图再测四格。按四格费用加总生成同开销固定策略与真实部署固定策略对照，不重复计入原生批数。预期窗口导致反转延迟，单靠频率无法区分方向。

## 11c 一位交接

沿用 11b。只用最近一批 k≥4（变化不晚于第 21 单）决定下一批，k 在返回值中保留用于外部审计，跨批只使用选择位，不再装载历史文件。分别运行两种反转顺序，测量相同位置、程序的实际开销。加测冷启默认恢复的早变链和晚变链，区分首批代价与后续滞后。

## 11d 分摊计时开销

基于 11c 冷启动 R。计时程序批末直接输出四字节执行序列，前三批用不计时的原版 M 或 R，第四批用带计时的相同策略重新观察，随后再从 VM 取序列。宿主只按返回的程序编号顺序安装，不按行情提前干预。首批也计时。用 9 批全晚变、全早变、第五批突转早变（恰逢观察）、第六批突转早变（刚错过观察）检验相对精简固定 R 能否盈利。比较实付与固定 9×23 A。计时批和普通批都用原生核验，未观察的批次无法更新经验。

## 11e 保护重采样批

保持 11d 长度和四条序列，只改 VM 返回的四批序列末项为带观察的 R，测试承诺期结束时先恢复能否降低最坏损失。另增加第二至第四批突变，逐批核对每次交接。固定策略单批收益取 11b 的原生对照。区分恢复保护代价与计时本身的费用。

## 11f 有限状态穷举

九批每批取第 4 或 23 单变化。按程序编号、位置、保护状态各跑一次原生批次，缓存完整净收益及 VM 返回的后续选择。每个世界重置且唯一跨批输入是未用完的选择序列，因此可以组合遍历 512 个二元序列。先和 11d/e 的 11 条完整原生实跑核对；组合数不计入原生批数。额外两批测不带账本的始终验证 BareVerify。计算各方案相对固定 M、R 和始终验证的优势范围、均值、最差与胜出数。均匀加权只作压力测试。

## 11g 由自己结算的余额学习两种模式的价值

取消 10n 收益表。仍为低价单变批，k≥4 和其余情形作为两个上下文（分界来自原实验）。个体在最后一笔入账后付费读取自身资源状态，按余额每 16 A 一档，分别记住两个上下文中 M/R 各自最近实测余额。零为未试，未试优先；否则选同一上下文中余额更高的模式，平手保留当前。用最近一批上下文预测下一批。不向 VM 提供另一方案收益、变化位置或未来标签。宿主按前批返回位安装，原样写入记忆。先跑早四批、晚四批、再早两批及反向顺序。逐项对照原生余额读数，核验未选模式不更新。单列结算后额外成本与实际批末净额，检验余额排序有无改变。

## 11h 抹除时点分组

同 11g 两条链。保留程序字节数、计时、余额读取、探索和记忆大小，干预版只把早变分组偏移从 2 改为 0，使所有观测覆盖同一对余额。比较逐批路径、初次相同动作费用、最终净额。分组可能防止覆盖早变记忆，也可能让个体在错误时刻切换。

## 11i 由个体选择结束计时

同 11g 分组学习。部署版在同一上下文已见两种模式后，VM 返回精简程序编号，后续整个实验期使用该模式，不再导入额外历史、不再付计时和分组开销。若另一模式未见则继续学习。以 8 批全早、全晚、两批晚后转早、两批早后转晚验证回本及错误锁定；再用晚早早的交错开头确认不把不同上下文凑成一对。精简模式仍按批计安装费，批间按返回编号执行。冻结假设不能泛化到变化市场。

## 11j 亏损后撤回关闭决定

比较 11i 直接冻结和加入退出条件。对已冻结的 M 程序，批末读取资源状态，若低于启动额 3000 A，VM 返回 3 切换至原版 R，否则返回 2 继续 M。计入查询和程序成本，不读取未来时点。观察时点在余下 VM 收尾前，单列观察余额与净费的符号偏差。测 8 批全晚、前两批晚后转早、仅第三批早、最后一批才早。假设减少连续亏损，但稳定时会承担额外测量成本。

## 复跑与核算

在仓库根目录运行以下 PowerShell。主模块同时包含 10 系列的旧账本回归。日志中的净额逐批从实际结算额减去安装、动作、VM 以及退出费用，未把每次重置的启动余额当作收入。并行测试的日志行可能交错，完整序列使用各实验的汇总行。

```powershell
$env:RUST_MIN_STACK='16777216'
New-Item -ItemType Directory -Force experiments/E001/local | Out-Null
cargo test --offline --locked -p ocee-world-kernel --lib b39_ledger -- --nocapture --test-threads=3 *> experiments/E001/local/B39-11-all.log
if($LASTEXITCODE -ne 0){throw 'Ledger regression failed'}
$log='experiments/E001/local/B39-11-all.log'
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
if($summary.Count -ne 665 -or ($summary | Measure-Object n -Sum).Sum -ne 12389){throw 'Missing batches'}
$summary | Sort-Object price,policy,rows,fee,n,path | Export-Csv experiments/E001/local/B39-11-all.csv -NoTypeInformation -Encoding utf8
Select-String '^(CHAIN|REVERSAL|COMPACT|PLAN|PROTECTED|SPACE|POOLED|DEPLOY|EXIT|test result)' $log | ForEach-Object {$_.Line}
```

### 怎么读输出

- 每批路径中的 S 是查表，H 是命中，M 是验证失配后查表。批间路径中的大写 M/R 表示关闭/开启恢复；11i/j 的小写 m/r 表示结束分组计时后选用的模式。11j 的 m 仍做一次批末余额检查。
- 11d/e 的 0、1 为精简 M、R，2、3 为计时 M、R。11i/j 使用独立程序编号，不能混用。程序由宿主安装，VM 自己给出后续选择。没有跨世界持续运行的单一进程。
- 11f 的 SPACE 行按规划策略、固定 M、固定 R、不记账始终验证的顺序给出 512 条组合路径总和。均值分别为 −2696（保护版 −2062.5）、−5539.5、207、6111 A。每条组合均有九批。固定 R 在这个面板每批净得 23 A，始终验证每批净得 679 A。
- 11g–j 的测量值来自个体读到的余额，读完后的比较、记录与退出另收费。余额量化为 16 A 一档，零档保留给未试过的选项，实验核对所有实际值可表示。选择位、记忆字节和付费路径均逐批核验。

### 适用范围

时点记忆限定为每批最多一次变化，且首次真实变化能在已购买验证时被看见。分界来自 10n；11g 起两种模式的余额比较来自自己的账本。价格、任务数量、目标标签与表大小都固定。精简程序的成本优势说明，当前证据支持个体能按经验改变选择，但不支持把这种机制宣称为通用最优策略。

## 11k 区分偶发损失和持续反转

固定 11j 两批晚变校准净额 −420 A。后六批穷举 64 种早晚序列，用原生实测 M（早 −1347，晚 +116）、检查 M（早 −1417，晚 +46）与 R（两者 +23）逐步结算。对照 11j 四条原生链。比较永久关闭、亏损后撤回、校准后固定恢复。分别考察独立同分布早变概率 q 和第三批起全程反转的概率 p，其余情形全晚变。求期望收益与两个固定选择的交点。这是离线敏感性分析，不把概率传给个体。

### 可复算结果

校准后始终 R 的八批净额为 −282 A。始终 M 在两种模型下的期望都是 276−8778x，其中 x 是后六批每批出现早变的边际概率。

- 独立模型中，撤回方案的期望为 −282 + (23−1463q)×Σ(1−q)^j，j 从 0 到 5。只有仍在监测时才有相对 R 的差额。与 R 的交点约 1.57%，与 M 的交点约 16.19%。每个决策只能依赖过去，而下一批独立，固定选择中较优的单批期望已是上界，监测还要付费。
- 持续反转模型中，撤回方案期望为 −144−1578p。与始终 M 的交点为 420/7200，与始终 R 的交点为 138/1578。只有 5.83% < p < 8.75% 左右才同时优于两个校准后的固定选择。区间内仍亏损，且不包括免校准的固定策略。该结论依赖两批校准、六批执行的固定期限。

```powershell
$checks=@{0=-144;1=-1722;32=-1607;63=-1722}
$cases=foreach($mask in 0..63){
    $plain=-420
    $guarded=-420
    $switched=$false
    $early=0
    foreach($j in 0..5){
        $hit=($mask -band (1 -shl $j)) -ne 0
        if($hit){$early++}
        $plain+=116-1463*[int]$hit
        if($switched){$guarded+=23}
        else{
            $guarded+=46-1463*[int]$hit
            $switched=$hit
        }
    }
    if($checks.ContainsKey($mask) -and $checks[$mask] -ne $guarded){throw 'Native mismatch'}
    [pscustomobject]@{mask=$mask;early=$early;plain=$plain;guarded=$guarded;recover=-282}
}
$cases | Export-Csv experiments/E001/local/B39-11k.csv -NoTypeInformation -Encoding utf8
$grid=foreach($i in 0..1000){
    $q=$i/1000.0
    $avg=0.0
    $mass=0.0
    foreach($case in $cases){
        $w=[Math]::Pow($q,$case.early)*[Math]::Pow(1-$q,6-$case.early)
        $avg+=$w*$case.guarded
        $mass+=$w
    }
    $expectedM=276-8778*$q
    if([Math]::Abs($mass-1) -gt 1e-9 -or $avg -gt [Math]::Max(-282.0,$expectedM)+1e-8){throw 'IID bound failed'}
    $persistent=(1-$q)*$cases[0].guarded+$q*$cases[63].guarded
    if($persistent -gt $expectedM -and $persistent -gt -282){$q}
}
$grid | Measure-Object -Minimum -Maximum
```

四条 11j 原生结果对应掩码 0、1、32、63，最低位为第三批。1001 个概率网格点均通过概率和与独立模型上界检查。持续反转模型中 0.059–0.087 共 29 个网格点满足严格优势。
