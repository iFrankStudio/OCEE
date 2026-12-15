# Summarize only complete G1g/G1h protocol runs. Read-only, no raw artifacts committed.
param(
    [Parameter(Mandatory=$true)][string]$Log,
    [string]$Compare
)
$ErrorActionPreference = 'Stop'

function Read-ProtocolRows([string]$Path) {
    $rows = @{}
    $passed = $false
    foreach ($line in Get-Content -LiteralPath $Path) {
        if ($line -match '^test protocol::paired_protocol \.\.\. ok$') { $passed = $true }
        if ($line -notmatch '^G1 stage=') { continue }
        if ($line -notmatch '^G1 stage=(\w+) remove=(true|false) initial=\(([^)]+)\) group=([ABCD]) seed=(\d+) flags=\[[^\]]+\] sends=(\d+) first=Some\(\d+\) ticks=(\d+) A=(\d+) import=(\d+) B=(\d+) fourth=(\d+) correct=(true|false) ret=Some\(U32\(([01])\)\)$') {
            throw "Unexpected G1 record in $Path"
        }
        $key = '{0}/{1}/{2}' -f $Matches[1], $Matches[4], $Matches[2]
        if ($rows.ContainsKey($key)) { throw "Duplicate $key" }
        $rows[$key] = [pscustomobject]@{
            Initial = $Matches[3]
            Seed = [int]$Matches[5]
            Sends = [int]$Matches[6]
            Ticks = [int]$Matches[7]
            A = [int]$Matches[8]
            B = [int]$Matches[10]
            Retrieved = $Matches[13] -eq '1'
            Correct = $Matches[12] -eq 'true'
            Raw = $line
        }
    }
    if (!$passed -or $rows.Count -ne 21) { throw "Missing completed 21-episode run in $Path" }
    $seeds = @{ Discovery=7; Same=25; Cross=25; Repair=8; Reuse=26 }
    foreach ($stage in $seeds.Keys) {
        foreach ($group in 'A','B','C','D') {
            $key = "$stage/$group/false"
            if ($rows[$key].Seed -ne $seeds[$stage]) { throw "Missing or wrong seed for $key" }
        }
    }
    $removed = $rows['Cross/D/true']
    if ($removed.Seed -ne 25 -or $removed.Initial -ne $rows['Cross/D/false'].Initial) {
        throw 'Unmatched removal control'
    }
    return $rows
}

$data = Read-ProtocolRows $Log
if ($Compare) {
    $baseline = Read-ProtocolRows $Compare
    foreach ($key in $data.Keys) {
        if ($data[$key].Raw -cne $baseline[$key].Raw) { throw "Changed episode $key" }
    }
}
# Cross and its removal branch share Discovery. Do not add them to the four-stage totals.
foreach ($group in 'A','B','C','D') {
    $main = foreach ($stage in 'Discovery','Same','Repair','Reuse') { $data["$stage/$group/false"] }
    [pscustomobject]@{
        Group = $group
        TotalA = ($main | Measure-Object A -Sum).Sum
        TotalB = ($main | Measure-Object B -Sum).Sum
        Sends = ($main | Measure-Object Sends -Sum).Sum
        Ticks = ($main | Measure-Object Ticks -Sum).Sum
        Billed = @($main | Where-Object { $_.B -gt 0 }).Count
        Retrieved = @($main | Where-Object { $_.Retrieved }).Count
        Completed = @($main | Where-Object { $_.Retrieved -and $_.Correct }).Count
    }
}
