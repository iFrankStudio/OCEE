# B39f.12 个体如何学习变化持续期

## 12a 付费观测与持续时间

基线 93e9531。沿用 11 系列每批 24 单、启动 3000 A、实收 120 A/单、验证费 8 A、64 行、种子 129，批内唯一变化发生在第 4 单（E，早变）或第 23 单（L，晚变）。研究对象是这种变化时点的市场状态能跨多少批持续。VM 从付费验证失配后的计数辨别 E/L，不读未来序列、nonce 含义或宿主标签。首批 R，此后按最近状态使用 R（恢复）或 M（关闭恢复）。首轮每批均计时。

VM 保留 LL、LE、EL、EE 四个相邻转移次数。按 Beta(1,1) 平滑的离开概率，几何持续期插件估计 D=(留在该状态次数+离开次数+2)/(离开次数+1)，以整数批向下取整。初始两批。估计是平稳马尔可夫假设下的近似，非后验均值。批尾未见离开就不补一次离开。每条短链小于 255 个转移。宿主按 VM 输出搬运原字节和安装程序，资金不继承。验收每次记忆、决策、实际转账、余额与逐 tick 重放。

先比较相同 E、L 频数的交替和连续序列各八批，与 11b 的精简 M/R 位置对照计算增量费用。预计连续序列的持续期更长。下一轮用实测费用检验何时值得续付计时。

## 12b 为下一批信息估值

观察 t 后，下一批 t+1 的交易模式已经由 t 决定，付费观测 t+1 才能改变 t+2 的行动。若 t 为 L，漏掉一次转早后再持续一批的代价为 1370 A，短暂转早即退时误开恢复少赚 93 A。用 1/D 近似每批跳转概率，预估续费价值 V=(1370−1463/D_E)/D_L。若 t 为 E，续费收益最多 93 A。基于 12a 的 221–225 A 加上估值程序，暂按 300 A 预算。V 严格超过预算才续费；冷启及间隔后强制获得相邻两次样本。未续费则下一批执行无监测的同一模式，再下一批重开计时。VM 在间隔前把上次状态设为未知，保留累计计数。不得把间隔两端当作相邻转移。

测试交替、连续、全晚、前早后晚再早各八批，独立核验每个跳过、重开、计数与估值比较，含安装、记忆、收尾费用。限单链最多 24 批，查表仅把上述不等式按整批数预编译，非行情标签。

## 12c 主动续费与同图反事实

12b 判据保留。新增 Priced，将 L 后观测 M 的费用改为实测 306 A；E 后收益上界仍小于 310 A。对照 Minimum 保留同图、同计数和成对采样，价值表清零，永不主动加购。用 EEEELEEE、ELEELEEE 两条链，第五批同为 L，D_L 同为 2，D_E 预计分别为 2、1，第六批续费应分化。再让第六批变化只持续一次，检验误购。每个条件比较同图实付、安装及监测次数，逐批检查输出。新实验单独覆盖价值判据的正例、空档和反转，原有训练链保持原价。

## 12d 八批穷举

提取同一交易 VM 在读入记忆后的纯计算段，用隔离执行重放全部 256 条八批序列。固定每批按 12c 收费，未观察批只扣原版的真实成本。先与 12c 六条实跑逐批决策、净额和记忆核对；此处不是新增原生交易。统计相对最低采样的胜平负、增量与相对固定 R 的结果。另按对称两状态马尔可夫模型重加权，初始早晚各半、每次切换概率 0/0.1/0.25/0.5/0.75/1，以观察持续性对估值的影响。

## 12e 与不计时的安全选择比较

沿用早晚两种环境。在相同 24 单、120 A/单条件独立复测 M、R、始终验证的早晚净额，再重放 12c 计时程序。以固定 R 为对照，假设付一次监测费就能准确知道接下来 h 批的状态并无偿逐批选择 M 或 R。这个不可实现的乐观上界用于判断付费的必要条件。估计覆盖计时成本至少需要多少批晚变。另比较始终验证，防止把局部优势当成全面胜利。

## 12f 真实价格持续期

保留 24 单、初始 3000、每单实收 120、64 行和原生逐笔核验。引入独立维度：批内验证单价固定，每批可以是便宜 C（8）或昂贵 H（120）。本轮固定第 4 单目标改变。对照 Lean、BareVerify 与带记忆的 BareVerify。后者从最后一次实际付费验证收据读取价格，复用 12a 相邻计数，价格低于 16 分为 C（仅此两价）。即使最后一次未命中，也须通过查表后保留该价格。VM 只读回单及自身记忆。用 CCCHHHHC 校准两种价格下持续期监测的实际额外开销，另用末单失配检验传递；不含主动停买。下一轮用两价下实测盈亏确定续费判据。

## 12g 决定续购和暂停长度

当前价下的下一批低价概率 p 取当前行转移至 C 的平滑频数。若 p×1456−(1−p)×1120 大于额外计量费，下一批保持付费监测和验证，否则切换到无监测 Lean。先按 300 A 估算，实测后重新校准。间隔后仍强制取相邻样本。高价下拒买时暂停 max(1,min(3,D_H−1)) 批；低价下拒买暂停一批。相同体积的对照总暂停一批。预先跑四批高价再四批低价、全低价、全高价，真实扣费核对估价并检查间隔不污染转移。固定开始时长未知，不提供终点。

## 12h 校准边界与暂停对照

冻结监测费 326 A。独立搜索转移计数可达状态，找到 CCCHCHCCHCCHC，此时 CC/CH=4/3、下一批低价权重 5/9，未扣计量费价值 311.11 A。将高价放在下一批，比较两版阈值的前 13 批轨迹和第 14 批实付。12g 的六链保持作对照，并对校准价复核高价后转低的两种暂停长度。再对全部八批价格组合执行隔离 VM，报告相对固定暂停、全查表及全验证的胜平负，按切换概率重新加权。

## 12i 批内先试价再购买

引入 10h 的 Calibrate。个体在首笔查表后，以第二笔实付报价与首笔提交计算费比较。低价继续验证，高价仅买一次。最后的实付价格送入同一持续期估计器。比较不带记忆、只计数和完整决策图在两种价格下的整批实际费用。决定后续批次时要区分试价和持续验证的经济价值。先测 C/H 两价同一目标路径，不用本轮测量反向修改本轮判断。

## 12j 让续费判据匹配试价后的损益

按 12i 价格，下一批低价概率 p 超过 689/1649 才续费（间隔后的配对规则不变）。加入相同图固定只暂停一批的对照。实跑 HHHHCCCC 和 CHHCCCHH，两条各八批，用 12i 计费检查逐批路径与记忆。对所有 256 条八批价格组合做隔离 VM 复算；与固定暂停、每批直接查表、每批验证、每批无计时试价比较，报告均值和最差代价。检验获益来自持续期判断还是批内提前止损。

## 12k 变化频率能否解释续费收益

冻结 12j 的两套策略和三个基线，复用 256 条八批隔离 VM 投影，不再拟合阈值。首批 C/H 各半，各相邻批独立以 q 翻转，按切换次数 k 计算各层平均净差，再用二项权重混合。检验低 q 时自适应是否超过固定暂停，以及是否能超过无记忆试价。若同一层内符号不一致，另查低价数量也相同的反例。同步复跑整个 duration 模块，核对原生账本。

复算命令如下。每条序列权重为 0.5 q^k (1−q)^(7−k)。

```powershell
$rows=foreach($line in Get-Content experiments/E001/local/B39-12j.log){
    if($line -notmatch '^EXPOSURE tape=([CH]{8}) path=([CH-]{8}) nets=\[(.+)\]'){continue}
    $t=$Matches[1]
    $a=[int[]]$Matches[3].Split(',')
    $k=@(1..7 | Where-Object {$t[$_] -ne $t[$_-1]}).Count
    [pscustomobject]@{tape=$t;k=$k;delta=$a[0]-$a[1];probe=$a[0]-$a[4];net=$a[0];lean=$a[2];raw=$a[4];verify=$a[3]}
}
if(($rows.tape | Sort-Object -Unique).Count -ne 256){throw 'Missing paths'}
$coeff=foreach($k in 0..7){
    $g=@($rows | Where-Object k -eq $k)
    Write-Host $k $g.Count ($g | Measure-Object probe -Average).Average
    ($g | Measure-Object delta -Sum).Sum
}
$prev=1
foreach($i in 0..10000){
    $q=$i/10000.0
    $v=0
    foreach($k in 0..7){$v+=0.5*$coeff[$k]*[math]::Pow($q,$k)*[math]::Pow((1-$q),(7-$k))}
    if($prev*$v -lt 0 -or $i%1000 -eq 0){Write-Host $q $v}
    $prev=$v
}
```

按 k 从 0 到 7，自适应减固定暂停的组内总差为 [1378,294,−349,−23412,−3794,9228,−1231,0]。网格上变号点落在 (0.2826,0.2827)、(0.6883,0.6884)、(0.8682,0.8683)，q=1 持平。令 x=q/(1−q)，多项式系数仅三次变号，按笛卡尔符号法则，三个区间已覆盖全部正根。自适应减无记忆试价的分层均值分别约 −750、−1555、−1961、−2592、−2763、−2341、−1771、−1095 A，所以任何此类对称混合都不能回本。

原生账本审计用以下命令，12a–j 对应提交 75e2dbb，先设置 `$env:RUST_MIN_STACK='16777216'`。后续若增加原生样本须按新协议调整批次数。

```powershell
cargo test --offline --locked -p ocee-world-kernel --lib b39_ledger::timing::duration -- --nocapture --test-threads=3 *> experiments/E001/local/B39-12-all.log
$log='experiments/E001/local/B39-12-all.log'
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
if($summary.Count -ne 249 -or ($summary | Measure-Object n -Sum).Sum -ne 5976){throw 'Missing batches'}
$summary | Sort-Object price,policy,rows,fee,n,path | Export-Csv experiments/E001/local/B39-12-all.csv -NoTypeInformation -Encoding utf8
```

## 12l 同频、同转移次数的时序反例

从 12j 选取 HHCCHHCC 与 HHCHHCCC。两者开头 HH、结尾 C，均四次高价，HH/HC/CH/CC 次数 2/2/1/2。比较自适应暂停和同图固定暂停，共 32 批。预期前者相对净差 −3569 A，后者 +1649 A。特意选择极端路径检验原生执行能否复现，不估计发生频率。

## 12m 恢复时是否仍要强制购买相邻样本

只改变 12j 试价程序的配对奖励，保持指令种类、成本、暂停、先验和计数不变。充分条件为下一批预期增益为正，取消间隔后无条件多买一批的规则。假设持续高价能少付，但高价转低时可能错失恢复，且更新的相邻转移减少。HHHHHHHH、HHHHHCCC 各跑两臂共 32 批，核对隔离 VM 的路径、余额与末次记忆。穷举 256 条八批路径，统计净差和有效相邻样本。

## 12n 恢复后第二笔观测的跨批价值

基线 4436aa1。复用 12m 日志，锁定个体在第五批看到 HH--H 的状态，前两次高价给出 HH=1，间隔期间不计数。假设单步不值得买但三批可能值得。枚举余下三批全部八种情况，核对隐藏两批的四种取值均不改变相同未来下的收益差。只用可见记录，比较固定平滑转移矩阵（H→C 为 1/3，C→H 为 1/2）、逐步更新的预测分布以及对称翻转敏感性。计算配对减放弃配对的期望净差，无新增原生运行，不向 VM 传未来信息。

令 p=P(C|H)，r=P(H|C)。配对后下一批 C 时，若再下一批 C，三批差为 +1920，否则 +271。配对后下一批 H 时，若末批 C，三批差 −1649，否则持平。总期望为 p[1920−1649(2−3p+p²+pr)]。固定矩阵直接代入，更新模型对 p~Beta(1,2)、r~Beta(1,1) 独立积分。后者只使用连续样本，故意忽略间隔两端对转移率的附加约束。以下逐路径积分更新的是假设中的环境路径权重，个体的计数仅使用实付样本。

```powershell
$cases=foreach($line in Get-Content experiments/E001/local/B39-12m.log){
    if($line -notmatch '^PAIR tape=HH([CH]{2})H([CH]{3}) forced=HH--H\S+ free=HH--H\S+ delta=(-?\d+)'){continue}
    [pscustomobject]@{hidden=$Matches[1];suffix=$Matches[2];gain=-[int]$Matches[3]}
}
$groups=$cases | Group-Object suffix
if($groups.Count -ne 8){throw 'Missing suffix'}
foreach($model in 'fixed','updated','0.1','0.5','0.75','1'){
    $total=0.0
    $mass=0.0
    foreach($g in $groups){
        if(($g.Group.hidden | Sort-Object -Unique).Count -ne 4 -or $g.Count -ne 4 -or ($g.Group.gain | Sort-Object -Unique).Count -ne 1){throw 'Hidden dependence'}
        $weights=@{HH=2;HC=1;CC=1;CH=1}
        $prev='H'
        $w=1.0
        foreach($s in $g.Name.ToCharArray()){
            $key=$prev+$s
            if($model -in 'fixed','updated'){
                $w*=$weights[$key]/($weights[$prev+'C']+$weights[$prev+'H'])
                if($model -eq 'updated'){$weights[$key]++}
            }elseif($prev -eq $s){$w*=1-[double]$model}else{$w*=[double]$model}
            $prev=[string]$s
        }
        $mass+=$w
        $total+=$w*$g.Group[0].gain
    }
    if([math]::Abs($mass-1) -gt 1e-9){throw 'Bad weights'}
    Write-Host $model $total
}
```

## 12o 让配对随高价持续证据退出

12n 模型仅见 k 次 HH、无其他转移时，令 a=k+2，配对相对于下一次暂停两批的预期差为 [1920−1649(2−5/(a+1)+6/((a+1)(a+2)))]/a。k=1 时 +62.85，k=2 时 −14.70 A。注意 k=2 实际会暂停三批，三批窗口内不会在末批回访，须重新评估。先把 k≤1 作为候选规则检验，不宣称全局最优。将配对奖励换成 previous/(当前行转高次数+1) 向下取整。previous=2 表示间隔，正常相邻时 previous=1 且转高计数为零只可能出现在低价行，该行本来就值得买。该规则对其他状态是外推。

原生对照全高价 13 批及前十高后三低 13 批，固定配对与新规则共 52 批，验证执行成本、路径和隔离 VM。控制相同的前十高价，枚举末三批，复算三批实际差及更新预测权重。

复算 12o 时在 12n 脚本中改读 B39-12o2.log，提取 EVIDENCE 的 suffix 和 delta（新规则减固定配对），每种 suffix 一条，起始权重 HH=3、其余为 1。按真实三批暂停计算，新规则收益为以下结果。

|预测|固定矩阵|更新预测|q=0.1|q=0.5|q=0.75|q=1|
|---|---:|---:|---:|---:|---:|---:|
|相对净差 A|225.94|191.58|373.03|−237.13|−288.30|−271|

## 12p 间隔两端的可见信息

检验忽略间隔两端的联系是否会改变 12n、12o 的续费结论。冻结已经执行的两个对照，不改原生策略。假设二状态一阶平稳转移、两行独立均匀先验，条件在首批 H，后续只用可见记录 HH--H、HH--HH---H。对每个历史枚举所有隐藏补全和三批未来，按每步对应行的平滑概率连乘后归一化，得到下一批低价概率和购买配对减暂停的期望收益。总计 (4+32)×8 条加权路径。比较忽略间隔的结果，核对预测分布归一和后验符号。此处只在离线分析器中积分，未计入 VM 的计算与存储费用。

以下复算使用 12m 的 HHHHH 前缀作未来差额查表，12n 已核实其与所有隐藏补全相同。12o 第十批前的两段缺口内只执行查表，单批净 −777 A，前缀损益相减抵消，跳过期间没有记忆写入。

```powershell
function Get-PathWeight([string]$path){
    $counts=@{HH=1;HC=1;CH=1;CC=1}
    $w=1.0
    for($i=1;$i -lt $path.Length;$i++){
        $src=$path.Substring($i-1,1)
        $key=$path.Substring($i-1,2)
        $w*=$counts[$key]/($counts[$src+'H']+$counts[$src+'C'])
        $counts[$key]++
    }
    return $w
}
foreach($history in 'HH--H','HH--HH---H'){
    $gains=@{}
    if($history.Length -eq 5){
        foreach($line in Get-Content experiments/E001/local/B39-12m.log){
            if($line -match '^PAIR tape=HHHHH([CH]{3}) .* delta=(-?\d+)$'){$gains[$Matches[1]]=-[int]$Matches[2]}
        }
    }else{
        foreach($line in Get-Content experiments/E001/local/B39-12o2.log){
            if($line -match '^EVIDENCE suffix=([CH]{3}) .* delta=(-?\d+)$'){$gains[$Matches[1]]=-[int]$Matches[2]}
        }
    }
    if($gains.Count -ne 8){throw 'Missing future'}
    $total=$cheap=$gain=$prior=0.0
    $width=($history -replace 'H','').Length
    for($mask=0;$mask -lt (1 -shl $width);$mask++){
        $path=$history
        for($i=0;$i -lt $width;$i++){
            $j=$path.IndexOf('-')
            $path=$path.Remove($j,1).Insert($j,('C','H')[($mask -shr $i) -band 1])
        }
        $prior+=Get-PathWeight $path
        foreach($s in $gains.Keys){
            $w=Get-PathWeight ($path+$s)
            $total+=$w
            if($s.StartsWith('C')){$cheap+=$w}
            $gain+=$w*$gains[$s]
        }
    }
    if([math]::Abs($total-$prior) -gt 1e-10){throw 'Mass mismatch'}
    Write-Host $history $total ($cheap/$total) ($gain/$total)
}
```

## 12q 对先验强度的敏感性

冻结 12p 数据和算法。两行先验均改为 Beta(α,α)，保持初始均值不动，只改变强度。用 α=0.25、0.5、1、2、4、8 检查两个历史的三批配对净差是否保持同号。共 1728 个加权组合。额外核对定向测试合并的 365 批原生账本。

将 12p 的 counts 四个初值全部改成 $alpha，外层循环遍历下表。差值均为买入减暂停，单位 A。

|α|HH--H|HH--HH---H|
|---:|---:|---:|
|0.25|−26.35|−605.43|
|0.5|−28.12|−529.55|
|1|−12.91|−404.57|
|2|20.87|−236.92|
|4|60.19|−67.38|
|8|91.65|62.20|

12k 核账脚本将 $log 改为 B39-12-all.log 和 B39-12o2.log 两个本地路径的数组，批次数 365，交易数 8760，输出 B39-12-q.csv。第二份日志用 `cargo test --offline --locked -p ocee-world-kernel --lib -- duration_evidence duration_optional duration_phase --nocapture --test-threads=3` 生成。
