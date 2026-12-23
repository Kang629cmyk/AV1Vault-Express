# Local portable staging. Never launches applications or publishes a release.
param([Parameter(Mandatory)][string]$Base,[string]$Library=$env:AV1VAULT_SHARED,
      [string]$Destination,[switch]$Zip)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
if(!$Library){$Library='J:/AV1Vault-Shared'}
$version=(Get-Content -LiteralPath "$repo/vmaf-stream.version" -Raw).Trim()
if($version -notmatch '^[0-9][a-z0-9._-]+$'){throw 'Invalid version lock'}
$source=(Resolve-Path -LiteralPath "$Library/vmaf-stream/$version").Path
$meta=Get-Content -LiteralPath "$source/version.json" -Raw|ConvertFrom-Json
if($meta.version -cne $version -or $meta.interface -ne 'pipehandle-v1'){throw 'Wrong VMAF version or interface'}
$Stream=Join-Path $source 'files'
$pin=Get-Content -LiteralPath "$repo/src/vmaf-stream.json" -Raw|ConvertFrom-Json
$names=@($pin.psobject.Properties)
if($names.Count -ne 7 -or @(Get-ChildItem -LiteralPath $Stream -Force).Count -ne 7){throw 'Expected seven VMAF files'}
foreach($item in Get-ChildItem -LiteralPath $Stream -Force){
    if($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       (Get-FileHash -LiteralPath $item.FullName).Hash -ne $pin.($item.Name)){throw "Unexpected runtime file: $($item.Name)"}
}
if(!$Destination){$Destination=Join-Path $repo "package/portable-$version"}
$dest=[IO.Path]::GetFullPath($Destination)
if((Test-Path -LiteralPath $dest) -or (Test-Path -LiteralPath "$dest.zip")){throw "Choose a new destination: $dest"}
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
$optional = Join-Path $dest 'bin/vmaf-stream'
[void][IO.Directory]::CreateDirectory($optional)
foreach($entry in $pin.PSObject.Properties){
    $to = Join-Path $optional $entry.Name
    Copy-Item -LiteralPath (Join-Path $Stream $entry.Name) -Destination $to
    if((Get-FileHash -LiteralPath $to).Hash -ne $entry.Value){throw "CUDA runtime mismatch: $($entry.Name)"}
}
Copy-Item -LiteralPath (Join-Path $baseDir 'LICENSES') -Destination $dest -Recurse
$licenseDir = Join-Path $dest 'LICENSES'
foreach ($notice in 'VMAF-BSD-2-Clause-Patent.txt','VMAF-component-notices.txt','LLVM-LICENSE.txt','Winpthreads.txt','MinGW-w64-runtime.txt','Rust-dependencies.txt') {
    Copy-Item -LiteralPath "$repo/docs/third-party/$notice" -Destination $licenseDir
}
Copy-Item -LiteralPath "$repo/THIRD-PARTY-NOTICES.md" -Destination "$licenseDir/THIRD-PARTY-NOTICES.txt" -Force
$appVersion = (Get-Item -LiteralPath (Join-Path $dest $exe)).VersionInfo.ProductVersion
$guide = Join-Path $repo 'docs/使用說明-README.txt'
if (!$appVersion -or !(Get-Content -LiteralPath $guide -Encoding UTF8 -TotalCount 1).Replace([char]0x3000, [char]32).Contains("v$appVersion ")) {
    throw 'Executable and portable guide versions differ'
}
foreach ($file in @($guide, "$repo/CHANGELOG.md", "$repo/LICENSE", "$repo/THIRD-PARTY-NOTICES.md")) {
    Copy-Item -LiteralPath $file -Destination $dest
}
Write-Output "Staged $($staged.Count + 1) mandatory and $(@($pin.PSObject.Properties).Count) optional files. EXE SHA256 $exeHash"

Copy-Item -LiteralPath "$repo/vmaf-stream.version" -Destination $dest
if(Get-ChildItem -LiteralPath $dest -Force -Recurse -Attributes ReparsePoint){throw 'Links cannot be shipped'}
if($Zip){
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($dest,"$dest.zip",[IO.Compression.CompressionLevel]::Fastest,$false)
}
