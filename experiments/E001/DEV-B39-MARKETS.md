# B39 跨市场经验与信息价值

## 9a 独立买方与经验迁移

基线 da003ad。每次启动新 World 和新托管账户，单笔 600 A，启动资金 3000 A，128 tick/epoch，观察界 32 tick。每个市场有不同 nonce、来源版本、排列及其他行。任务始终查询同一标签，目标值是 29 字节，竞争环境由该值是否改变定义。沿用已有 committed table 买方，答案必须含本次 nonce。个体不知道未来变化。相同程序由宿主重新安装。宿主经普通付费读导出上一市场的 /self/out，再按原字节写入下一市场 /self/in，不复制余额、活动帧或世界。冷启动放空字节。导入、导出和安装均计费。单条实验链少于 255 个市场。

VM 记录观测次数 n、相邻变化数 c 和上一次目标值。用 (c+1)/(n+1) 做 Beta(1,1) 平滑后的下一次变化概率，n 包含不构成转移的首个观察。先验证全量查表、每次付费验证、清空记忆三种对照。验证通过时用新 nonce 和记忆构造候选，付费读取当前买方的答案承诺并在 VM 计算 SHA-256；不匹配则全量查表。验收每单确实入账、每个动作与版本、记忆内容、费用守恒和逐 tick 重放。一次记忆命中必须避免一次全表读取。

## 9b 概率学习与购买判据

基线 223a86e（9a，首条提交标题误为 undefined）。冻结实测验证增量 36 A、命中避免费用 119 A。VM 以 n-c 为平滑后的保持权重，n+1 为分母，比较 119×(n-c) 和 36×(n+1)，严格大于才验证。使用整数连加，无宿主传入概率或行动标签。用稳定、每次变化、先变后稳、先稳后变四个 8 市场序列检查每个选择、独立计数和终值，保持 9a 其他条件。与始终查表、始终验证对照，单列新增安装成本。

## 9c 低成本近似

同样的历史和四种市场序列。将临界命中率 36/119 近似为 1/3（等于时也购买）。在 VM 以 floor(floor(n/(n-c))/3)==0 判定。比较同一行动路径的总成本及反转适应。另构造观察 n=15、变化 c=10 的边界，命中率 5/16 时精确策略买，近似策略不买。

## 9d 根据实际付费更新估值

沿用 9c 预算。只在验证后读取 ReadMetered 返回的实际费用，以第 32 字节记住，初值 8。估算 K=floor(119/(29+上次价格))，K×(n-c)>n 时买，保守取整，K=0 也须安全退出。比较固定阈值与自适应，8 个稳定市场分别维持低价、维持高价、先低后高再恢复，并对持续变化作低价对照。假设涨价使购买减少，停止购买会遮蔽降价。逐步核对价格来源、动作、费用和净得。

## 9e 重新采样

同 9d 的四组 8 市场。增加 Refresh，拒买时若已完成市场数为 3 的倍数则重新采样。预测降价后最多三次机会内重新购买，持续高价和持续变化会被迫多付费。按实际总费比较是否抵消程序成本。额外验证覆盖了仅在购买时才能更新的价格及错误复购风险。

## 9f 同等程序体积的消融

9e 不同程序总成本包含体积差。为分离决策收益，复制 Refresh 同一图，分别把刷新余数比较目标 0 改成不可达的 3（关闭探索），把价格加数寄存器替换为常量 8（冻结估价），或把变化计数替换为常量 0（忽略变化）。保留相同数量的指令、读写、记忆更新能力，核对序列化字节数和冷启动成本。沿用每市预算与四条序列。若探索有行动收益，恢复组相对禁用探索应省钱；若变化计数有用，持续变化应比忽略变化省钱。该对照解释机制，部署成本仍按 9e 报告。

## 9g 让过时的报价向先验回归

9f 的强制探索不顾变化风险。新增 Decay，主动不购买才让价格估计变为 floor((估价+8)/2)，购买后由实付覆盖。首单仍用 8。保留原变化概率与 K，检验能否恢复低价购买同时避免连续变化时强制探测。沿用 9e 四序列与预算，按实际部署费比较，检查每次输出的是估计值而非伪造收据。

## 9h 混合变化与概率评分

冻结 9g。新建 12 市场序列，变化指示为 00001001000、11110110111、00000111111、11111000000，配同一报价 12,12,96,96,96,20,20,20,64,64,12,12。四策略 Search、Compact、Adaptive、Decay 共 192 市场，每市条件同前。审计实际价格与动作。逐次以历史预测下一次变化，Brier 均方误差与常数 0.5（0.25）和最近三次变化的平滑预测对比。最近三次仅离线诊断。预测长期计数在反转时失效。比较各路径收益，不调整阈值。

## 9i 三次转移的有限记忆

同 9h 场景增加 Recent，冻结 9c 的 1/3 阈值。用第二字节编码一个前导 1 和最近至多三个变化位；VM 的两张小表由所有可能历史的位数和置位数生成，分别表示更新前移位和是否达到购买阈值。没有市场编号、价格或未来观测。用真实轨迹后缀独立核验所有字节、动作。假设反转后能更快停买或复购；与 Compact 比较净费，记录短窗口误判。此轮是同样本机制验证。

## 9j 价格相位对照与回归

固定 9h 的目标序列、12 笔价格及决策程序，循环左移价格 6 位。比较 Compact、Recent、Decay 在两组价格相位下的路径和总费。前两者不看价格，动作须保持一致，费用差必须等于同一批购买时点的价差之和；Decay 可改变路径。按每组实付与 Search 的 6882 A 比较，报告优劣是否反转。复跑跨轮规则、真实收益重试与整个跨市场模块，核对日志与忽略规则。

## 复跑与解释

在 OCEE 根目录的 PowerShell 运行以下命令。原始输出仅存项目内已忽略目录。

```powershell
$env:RUST_MIN_STACK='16777216'
New-Item -ItemType Directory -Force experiments/E001/local | Out-Null
cargo test --offline --locked -p ocee-world-kernel --lib b39_markets -- --nocapture b39_paid_retry b39_rule_switch *> experiments/E001/local/B39-9j.log
if ($LASTEXITCODE -ne 0) { throw 'B39 regression failed' }
Select-String '^B39_(PRICE|PROB|SCORE)|^test result' experiments/E001/local/B39-9j.log
```

路径 S 表示直接查表，H 表示购买验证后复用，M 表示购买后发现不匹配再查表。序列净收益为 credits 减 cost，包含每个世界的重新安装。9j 的混合序列标签后缀 6 表示同一价格序列左移六位。四条人工路径用于寻找机制和反例，不能视为独立随机抽样。评分按每条序列的 11 个已发生转移求均值，首次观察不计分。

个体实际观察目标、扣费和收据，未获得未来标签。估价中的 119、28 和低价先验 8 来自实验设计，尚未由个体自主辨识全部开销。变化概率只针对固定标签的相邻值，不能推及整张表。各策略的记忆编码固定，未做任意格式互转。这里只验证宿主按字节传递记忆的可行性，未实现自主迁移或跨市场余额续存。

## 9k 让首笔验证跨越购买阈值

更正 9j 检查点末句的算术错误。96 对应 K=0，64 对应 K=1，二者都不会主动购买。左移六位也改变其他价格，第二市 12 变为 20，K 都为 2。新增左移三位，第二市改为 96。沿用 9j 的 12 市场、四条目标和三策略，新增 144 次访问。固定价格估计的两组仍须逐项满足价差恒等式。预期 Decay 第二市购买后第三市立即放弃，验证价格反应是否改变净收益排序。

## 9l 全相位离线核算

只对不读取价格的 Compact 和 Recent，沿用每市 3000 A、相同目标与预算，依照验证时点的价格差调整 9k 账本，遍历 12 种循环平移。假设稀变组稳健优于全查表，下降反转的排名可能随相位变化。用偏移 0/3/6 的原生费用交叉核验，任一不符就停止推算。剩余相位是反事实计算，不能计入原生市场数。先按上方复跑命令将日志名改为 B39-9k.log，在仓库根目录运行以下脚本。

```powershell
$log='experiments/E001/local/B39-9k.log'
$rows=foreach($line in Get-Content $log){
    if($line -match ' tape=check'){continue}
    if($line -match '^B39_(PROB|PRICE) strategy=(\w+) tape=(\w+) path=([HSM]+) cost=(\d+) credits=(\d+)$'){
        [pscustomobject]@{panel=$Matches[1];strategy=$Matches[2];tape=$Matches[3];path=$Matches[4];cost=[int]$Matches[5];credits=[int]$Matches[6];net=[int]$Matches[6]-[int]$Matches[5]}
    }
}
if($rows.Count -ne 92){throw 'missing data'}
$rows | Sort-Object panel,strategy,tape | Export-Csv experiments/E001/local/B39-9k.csv -NoTypeInformation -Encoding utf8
$prices=12,12,96,96,96,20,20,20,64,64,12,12
$phaseRows=foreach($row in $rows){
    if($row.strategy -notin 'Recent','Compact' -or $row.tape -notin 'rare','often','rise','fall'){continue}
    for($offset=0; $offset -lt 12; $offset++){
        $cost=$row.cost
        for($j=0; $j -lt 12; $j++){
            if($row.path[$j] -ne 'S'){$cost+=$prices[($j+$offset)%12]-$prices[$j]}
        }
        if($offset -in 0,3,6){
            $tag=if($offset){$row.tape+$offset}else{$row.tape}
            $actual=@($rows | Where-Object {$_.strategy -eq $row.strategy -and $_.tape -eq $tag})
            if($actual.Count -ne 1 -or $cost -ne $actual[0].cost){throw "phase mismatch $tag"}
        }
        [pscustomobject]@{strategy=$row.strategy;tape=$row.tape;offset=$offset;cost=$cost;net=7200-$cost;gainVsSearch=6882-$cost}
    }
}
if($phaseRows.Count -ne 96){throw 'missing phases'}
$phaseRows | Export-Csv experiments/E001/local/B39-9l.csv -NoTypeInformation -Encoding utf8
$phaseRows | Group-Object strategy,tape | ForEach-Object {
    $stats=$_.Group | Measure-Object cost -Minimum -Maximum -Average
    $wins=@($_.Group | Where-Object {$_.gainVsSearch -gt 0}).Count
    "$($_.Name) $($stats.Minimum) $($stats.Maximum) $($stats.Average) wins=$wins"
}
```

## 9m 预测反例的原生验证

锁定 9l 预测。给 9h 下降序列分别配偏移 9/10/11 的价格，Compact 与 Search 各跑 36 市场。直接验证真实总成本是否等于预测的 6827/6871/6863 A 与 6882 A。核对两组绝对费用和相对路径。仅复验模型选出的正例，不新增独立发现。9l 脚本保留 9k 口径，排除新增的 check 前缀。

## 读数示例

- 固定 8 A 的八个市场中，全查表净得 218 A。稳定序列下 Compact 净得 730 A，持续变化时为 77 A。二者都成功交付八次，是否省下查询费决定了最后差额。
- 等体积对照中，恢复低价让探索省 136 A，持续高价让探索多付 62 A。真实部署时还有额外程序成本，9e 的恢复组反而多花 113 A。两类比较回答的问题不同。
- 在混合序列中，突变时缩短记忆能改善预测。9h 的长期 Brier 为 0.28550，近期为 0.16215，误差越小越好。9i 上升反转组对应的总支出从 7212 降至 7134 A，仍高于全查表的 6882 A。
- 跨市重装成本、历史长度、探测引发的额外计算及价格观察机会均会影响净收益。以上结果仅覆盖小规模可重放世界。
