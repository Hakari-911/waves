# Publie une version de Waves dans le depot prive : .\publier.ps1 1.1.0 "Ce qui change"
# Le code va sur la branche main. Le programme va seul dans une etiquette v1.1.0, que Waves telecharge.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version, [Parameter(Mandatory)][string]$Nouveautes, [switch]$SansEnvoi)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Invoke-Git { $r = & git @args; if ($LASTEXITCODE) { throw "git $($args[0]) a echoue" }; $r }
if (& git tag --list "v$Version") { throw "La version $Version existe deja." }
$utf8 = New-Object Text.UTF8Encoding $false
$toml = [IO.File]::ReadAllText("$PSScriptRoot\Cargo.toml")
[IO.File]::WriteAllText("$PSScriptRoot\Cargo.toml", ([regex]'(?m)^version = "[^"]+"').Replace($toml, "version = `"$Version`"", 1), $utf8)
& cargo build --release; if ($LASTEXITCODE) { throw 'La compilation a echoue.' }
$cible = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\target" }
$notes = "$PSScriptRoot\dist\NOUVEAUTES.txt"
$null = New-Item -ItemType Directory -Force "$PSScriptRoot\dist"
[IO.File]::WriteAllText($notes, $Nouveautes, $utf8)
Invoke-Git add -A
if (& git status --porcelain) { Invoke-Git commit -q -m "Waves $Version" -m $Nouveautes }
$exe = Invoke-Git hash-object -w --no-filters "$cible\release\WavesMusic.exe"
$txt = Invoke-Git hash-object -w --no-filters $notes
$liste = "$PSScriptRoot\dist\arbre.txt"
[IO.File]::WriteAllText($liste, "100644 blob $txt`tNOUVEAUTES.txt`n100755 blob $exe`tWavesMusic.exe`n", $utf8)
$arbre = cmd /c "git mktree < `"$liste`""; if ($LASTEXITCODE) { throw 'git mktree a echoue' }
Remove-Item $liste
$commit = Invoke-Git commit-tree $arbre -m "Waves $Version"
Invoke-Git tag "v$Version" $commit
Copy-Item "$cible\release\WavesMusic.exe" "$PSScriptRoot\dist\WavesMusic.exe" -Force -ErrorAction SilentlyContinue
if (-not $SansEnvoi) { Invoke-Git push origin main "v$Version" }
"Waves $Version est publie."
