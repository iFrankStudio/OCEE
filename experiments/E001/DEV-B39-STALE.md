# B39f.14 学习旧经验失效的风险

## 14a 跨期观测的含义

基线 41012ed。沿用 13h、13w。每段历史有前后两期，每期两个市场各两批，首批等概率，第二批由翻转率决定。每期共享型两市共用均匀翻转率，重抽型分别独立；不同期重新抽参数。初始类型等概率，跨期以 ε 切换类型。不同段独立，ε 固定。个体仅知分期位置与生成模型，不知类型或切换标签。

同一期两市翻转指示一致，等价于四张收据高价次数为偶数，在两型下概率分别 2/3、1/2。两期指示不同等价于八张收据总高价次数为奇数。未换型时不同概率 (4/9+1/2)/2=17/36，换型时 1/2。因此观测不一致率为 (17+ε)/36。不得把一次不一致当成真实换型。

VM 以单字节保存 9×不一致段数，每段前七批累加高价次数，末批按奇偶更新。最多 16 段。枚举每个可达计数及所有 256 种价格输入，并在两段真实价格 CHCH/CCCH、CCCH/CHCC 上连续执行 16 批。核对收据、记忆、计量成本及逐 tick 重放。交易条件与 13a 一致，相对无记忆试价计增量费用。

## 14b 风险估计与先验锁定

先检验两个候选 ε=0、0.1，初始等权，真实风险在生命期固定。按历史不一致段数的二项似然更新。比较下一万次任务启用 13v 的整套采样与决策、或直接不监测。13w 已计后续取样成本，两型初始各半，与旧记录独立。先只考虑历史 1、8、16 段，枚举所有计数和条件收益，核对完美识别风险的回报上限。扩展至 64、256、1024 段仅作离线灵敏度分析，不超范围写入 VM。

```powershell
function Measure-RiskEvidence([double]$low,[double]$high,[int]$n){
    $a=3148.228492110646
    $b=-3942.4966572547933
    $gain=$mass=$on=0.0
    $logChoose=0.0
    $cut=-1
    foreach($j in 0..$n){
        $stable=[math]::Exp($logChoose+$j*[math]::Log($low)+($n-$j)*[math]::Log(1-$low))
        $fragile=[math]::Exp($logChoose+$j*[math]::Log($high)+($n-$j)*[math]::Log(1-$high))
        $post=0.1/(1+[math]::Exp($j*[math]::Log($low/$high)+($n-$j)*[math]::Log((1-$low)/(1-$high))))
        if([double]::IsNaN($post)){throw 'Undefined posterior'}
        if($j -eq 0){$min=$post}
        $mass+=($stable+$fragile)/2
        $v=($stable*$a+$fragile*$b)/2
        if($v -gt 0){$gain+=$v;$on+=($stable+$fragile)/2;$cut=$j}
        if($j -lt $n){$logChoose+=[math]::Log(($n-$j)/($j+1))}
    }
    if([math]::Abs($mass-1) -gt 1e-8 -or $gain -gt $a/2){throw 'Bounds'}
    Write-Host $n $min $post $cut $on $gain
}
foreach($n in 1,8,16,64,256,1024){Measure-RiskEvidence (17/36) (17.1/36) $n}
```

输出为段数、后验风险均值上下限、最后一个启用计数（−1 表示全不买）、启用概率、后续万次任务的平均增益。初版用两个概率相除，在 1024 段全不一致时两者都下溢，出现 NaN。改为对数似然比并重跑，增加非数检查。

## 14c 同期多对证据

保持每段两期的类型独立切换模型。每期 m 对市场，给定类型每对独立抽参数。每期用等先验最大似然分类，若 j 对一致时 (2/3)^j(1/3)^(m−j) 大于 (1/2)^m 判为共享；只保留两次分类是否相同。先固定 128 张历史收据，在 m=1、2、4、8、16 间分配，再固定 16 段。按二项分类混淆概率精确校正误判，比较复用历史的期望净增益。

在 14b 定义函数后执行以下命令。另加 32、64 对两档作固定段数的高信息参照。

```powershell
foreach($m in 1,2,4,8,16,32,64){
    $s=$r=0.0
    $choose=1.0
    foreach($j in 0..$m){
        $x=[math]::Pow(2,$j)/[math]::Pow(3,$m)
        $y=[math]::Pow(0.5,$m)
        if($x -gt $y){$s+=$choose*$x;$r+=$choose*$y}
        $choose*=($m-$j)/($j+1)
    }
    $low=$s*(1-$s)+$r*(1-$r)
    $high=$low+0.1*($s-$r)*($s-$r)
    Write-Host m $m $low $high
    if($m -le 16){Measure-RiskEvidence $low $high (16/$m)}
    Measure-RiskEvidence $low $high 16
}
```
