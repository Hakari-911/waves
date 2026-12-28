# Publie une version de Waves dans le depot public : .\publier.ps1 1.4.0
# Ecrire d'abord son journal en tete de CHANGELOG.md : Waves et GitHub affichent ce fichier.
# Le code va sur la branche main. Le programme va seul dans une etiquette v1.1.0, que Waves telecharge.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version, [switch]$SansEnvoi)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Invoke-Git { $r = & git @args; if ($LASTEXITCODE) { throw "git $($args[0]) a echoue" }; $r }
if (& git tag --list "v$Version") { throw "La version $Version existe deja." }
$utf8 = New-Object Text.UTF8Encoding $false
$journal = [IO.File]::ReadAllText("$PSScriptRoot\CHANGELOG.md")
$tete = [regex]::Match($journal, '(?s)<details open>.*?<b>([^<]+)</b>.*?</summary>(.*?)</details>')
if ($tete.Groups[1].Value -ne $Version) { throw "CHANGELOG.md commence par la version $($tete.Groups[1].Value), pas $Version." }
$Nouveautes = $tete.Groups[2].Value.Replace('### ', '').Trim()
# Le meme journal sur la page d'accueil du depot.
$lisezmoi = [IO.File]::ReadAllText("$PSScriptRoot\README.md")
$blocs = $journal.Substring($journal.IndexOf('<details open>')).Trim()
$i = $lisezmoi.IndexOf('<!-- journal -->') + 16; $j = $lisezmoi.IndexOf('<!-- fin -->')
[IO.File]::WriteAllText("$PSScriptRoot\README.md", $lisezmoi.Substring(0, $i) + "`n`n" + $blocs + "`n`n" + $lisezmoi.Substring($j), $utf8)
$toml = [IO.File]::ReadAllText("$PSScriptRoot\Cargo.toml")
[IO.File]::WriteAllText("$PSScriptRoot\Cargo.toml", ([regex]'(?m)^version = "[^"]+"').Replace($toml, "version = `"$Version`"", 1), $utf8)
& cargo build --release; if ($LASTEXITCODE) { throw 'La compilation a echoue.' }
$cible = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\target" }
$notes = "$PSScriptRoot\dist\NOUVEAUTES.txt"
$null = New-Item -ItemType Directory -Force "$PSScriptRoot\dist"
[IO.File]::WriteAllText($notes, $Nouveautes, $utf8)
Invoke-Git add -A
if (& git status --porcelain) { Invoke-Git commit -q -m "Waves $Version" -m $Nouveautes -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>" }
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
if (-not $SansEnvoi) {
    # Un Waves ouvert sur ce PC regarde tout de suite, sans attendre sa prochaine recherche.
    $signal = $null
    if ([Threading.EventWaitHandle]::TryOpenExisting('Local\WavesNouvelleVersion', [ref]$signal)) { $null = $signal.Set(); $signal.Dispose() }
}
"Waves $Version est publie."
