# Builds dist\VoiceGG-Portable-x64.zip and, given Inno Setup's compiler, dist\VoiceGG-Setup-x64.exe.
param([string]$Iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe")
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
# Keeps the folders of whoever builds it out of the programs. Its own target folder, because other
# flags would make every normal build start again.
# Lets the window offer to tell about new versions.
$env:VOICEGG_REPOSITORY = 'Calcrack/VoiceGG'
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~ --remap-path-prefix=$PWD=."
cargo build --release --locked --target-dir target\dist
Remove-Item Env:RUSTFLAGS
if ($LASTEXITCODE) { throw 'build failed' }
python installer\notices.py
if ($LASTEXITCODE) { throw 'licences need attention' }

foreach ($exe in 'voicegg.exe', 'voicegg-engine.exe') {
    $text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$PWD\target\dist\release\$exe"))
    if ($text.Contains($env:USERPROFILE)) { throw "$exe contains a personal folder" }
}

$files = 'target\package\VoiceGG'
if (Test-Path $files) { Remove-Item $files -Recurse -Force }
New-Item -ItemType Directory -Force $files, dist | Out-Null
Copy-Item target\dist\release\voicegg.exe $files\VoiceGG.exe
Copy-Item target\dist\release\voicegg-engine.exe $files\
Copy-Item LICENSE, THIRD_PARTY_NOTICES.md, installer\LEEME.txt $files\

# The AI model and the cable driver are other people's work and must never be shipped.
$extra = Get-ChildItem $files -Recurse -File | Where-Object { $_.Name -notin 'VoiceGG.exe', 'voicegg-engine.exe', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'LEEME.txt' }
if ($extra) { throw "unexpected files: $extra" }
Compress-Archive $files dist\VoiceGG-Portable-x64.zip -Force

$icon = Get-ChildItem target\dist\release\build\voicegg-*\out\voicegg.ico | Sort-Object LastWriteTime | Select-Object -Last 1
$version = (Select-String Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if (Test-Path $Iscc) {
    & $Iscc /Q "/DVersion=$version" "/DFiles=$(Resolve-Path $files)" "/DOut=$(Resolve-Path dist)" "/DIcon=$($icon.FullName)" installer\voicegg.iss
    if ($LASTEXITCODE) { throw 'installer failed' }
} else { Write-Warning "Inno Setup not found at ${Iscc}: only the portable version was built." }
Get-ChildItem dist | Select-Object Name, Length
