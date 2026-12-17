# Stage only a local acceptance build. No applications are launched.
param([Parameter(Mandatory)][string]$Base,[Parameter(Mandatory)][string]$Stream)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$dest = Join-Path $repo 'package\stream-lab'
if(Test-Path -LiteralPath $dest){ throw "Use a fresh staging directory. Existing files left intact: $dest" }
$baseDir = (Resolve-Path -LiteralPath $Base).Path
$manifest = Get-Content -LiteralPath (Join-Path $baseDir 'SHA256SUMS.txt') -Encoding UTF8
$staged = @()
foreach ($line in $manifest) {
    if(!$line.Trim()){continue}
    if($line -notmatch '^([0-9a-f]{64})\s+\*?(.+)$'){throw 'Bad manifest entry'}
    $hash = $Matches[1]
    $name = $Matches[2].Replace('\','/')
    if ($name -eq 'AV1Vault-Express.exe'){continue}
    if ($name -notmatch '^bin/[a-z0-9_./+-]+$' -or $name.Contains('..') -or $name.StartsWith('bin/vmaf-stream/')){throw "Unexpected base file $name"}
    $from = Join-Path $baseDir $name
    $to = Join-Path $dest $name
    [void][IO.Directory]::CreateDirectory((Split-Path $to -Parent))
    Copy-Item -LiteralPath $from -Destination $to
    if((Get-FileHash -LiteralPath $to).Hash -ne $hash){throw "Base mismatch $name"}
    $staged += "$hash *$name"
}
foreach($n in 'bin/ffmpeg.exe','bin/ffprobe.exe','bin/NVEncC/NVEncC64.exe'){
    if(!(Test-Path -LiteralPath (Join-Path $dest $n))){throw "Missing $n"}
}
$exe = 'AV1Vault-Express.exe'
Copy-Item -LiteralPath (Join-Path $repo "target/release/$exe") -Destination $dest
$exeHash = (Get-FileHash -LiteralPath (Join-Path $dest $exe)).Hash.ToLowerInvariant()
$utf = [Text.UTF8Encoding]::new($false)
[IO.File]::WriteAllLines((Join-Path $dest 'SHA256SUMS.txt'),[string[]](@("$exeHash *$exe") + $staged),$utf)
# Optional files are independently pinned inside the executable so a missing GPU component allows CPU scoring.
$pin = Get-Content -LiteralPath (Join-Path $repo 'src/vmaf-stream.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$optional = Join-Path $dest 'bin/vmaf-stream'
[void][IO.Directory]::CreateDirectory($optional)
foreach($entry in $pin.PSObject.Properties){
    $to = Join-Path $optional $entry.Name
    Copy-Item -LiteralPath (Join-Path $Stream $entry.Name) -Destination $to
    if((Get-FileHash -LiteralPath $to).Hash -ne $entry.Value){throw "CUDA runtime mismatch: $($entry.Name)"}
}
Copy-Item -LiteralPath (Join-Path $baseDir 'LICENSES') -Destination $dest -Recurse
Copy-Item -LiteralPath (Join-Path $repo 'docs/stream-lab.md') -Destination $dest
Write-Output "Staged $($staged.Count + 1) mandatory and $(@($pin.PSObject.Properties).Count) optional files. EXE SHA256 $exeHash"
