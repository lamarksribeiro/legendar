# Builds dist\Legendar (a folder that runs as it is) and dist\Legendar-Setup-<version>.exe.
# Needs Rust, Visual Studio with C++ and CMake, 7-Zip and Inno Setup 6. `-Only programs` just fetches mpv and the others.
param([ValidateSet('all', 'programs')] $Only = 'all')
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-Location "$PSScriptRoot\..\.."
$cache = 'target\programs'
$dist = 'dist\Legendar'

# Other people's programs that go along: fixed versions, checked. Licences and sources: THIRD_PARTY.md.
$programs = @(
    @{ url = 'https://github.com/electron/rcedit/releases/download/v2.0.0/rcedit-x64.exe'
       sha256 = '3e7801db1a5edbec91b49a24a094aad776cb4515488ea5a4ca2289c400eade2a'; take = @() }
    @{ url = 'https://github.com/mpv-player/mpv/releases/download/v0.42.0/mpv-v0.42.0-x86_64-pc-windows-msvc.zip'
       sha256 = '8dd69cbab079086765fa5d873c09513b2834b85d146c1301718a757e8c0595ef'; take = 'mpv.exe', 'vulkan-1.dll' }
    @{ url = 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.7z'
       sha256 = '835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c'; take = 'ffmpeg.exe', 'ffprobe.exe', 'LICENSE' }
    @{ url = 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe'
       sha256 = '4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6'; take = 'yt-dlp.exe' }
)
New-Item -Force -ItemType Directory $cache, "$cache\bin" | Out-Null
foreach ($p in $programs) {
    $file = Join-Path $cache (Split-Path -Leaf $p.url)
    if (-not (Test-Path $file)) { Invoke-WebRequest -UseBasicParsing $p.url -OutFile $file }
    $got = (Get-FileHash $file).Hash
    if ($got -ne $p.sha256) { Remove-Item $file; throw "checksum mismatch in ${file}: $got" }
    if ($file -like '*.exe') { foreach ($t in $p.take) { Copy-Item -Force $file "$cache\bin\$t" }; continue }
    foreach ($t in $p.take) {
        if (Test-Path "$cache\bin\$t") { continue }
        7z e -y "-o$cache\bin" $file $t -r | Out-Null
        if ($LASTEXITCODE -or -not (Test-Path "$cache\bin\$t")) { throw "$t is not in $file" }
        # The window and the taskbar show mpv's icon.
        if ($t -eq 'mpv.exe') {
            & "$cache\rcedit-x64.exe" "$cache\bin\mpv.exe" --set-version-string FileDescription 'Legendar (mpv)'
            if ($LASTEXITCODE) { throw 'rcedit failed' }
            & "$PSScriptRoot\icon.ps1" "$cache\bin\mpv.exe" assets\icons\legendar.ico IDI_ICON1
        }
    }
}
if ($Only -eq 'programs') { return }

$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked
if ($LASTEXITCODE) { throw 'cargo build failed' }

if (Test-Path dist) { Remove-Item -Recurse -Force dist }
New-Item -ItemType Directory "$dist\bin" | Out-Null
Copy-Item "$cache\bin\*" "$dist\bin"
Copy-Item LICENSE, THIRD_PARTY.md, README.md $dist
# In a terminal, `legendar` finds the .com first, which prints there; shortcuts open the .exe, the same without a console.
Copy-Item target\release\legendar.exe "$dist\legendar.com"
$exe = [IO.File]::ReadAllBytes((Resolve-Path target\release\legendar.exe))
$exe[[BitConverter]::ToInt32($exe, 0x3c) + 0x5c] = 2 # the PE field that says console (3) or window (2)
[IO.File]::WriteAllBytes((Join-Path (Resolve-Path $dist) 'legendar.exe'), $exe)
# OpenMP is the one runtime that Visual C++ does not link statically.
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
$omp = Get-ChildItem "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.OpenMP\vcomp140.dll" | Select-Object -Last 1
Copy-Item $omp.FullName $dist

$version = [regex]::Match((Get-Content -Raw Cargo.toml), '(?m)^version = "(.+?)"').Groups[1].Value
$iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
& $iscc /Qp "/DVersion=$version" packaging\windows\legendar.iss
if ($LASTEXITCODE) { throw 'Inno Setup failed' }
Get-ChildItem dist -File | ForEach-Object { "$((Get-FileHash $_).Hash.ToLower())  $($_.Name)" | Set-Content -Encoding ascii "$($_.FullName).sha256"; "$($_.Name)  $([math]::Round($_.Length / 1MB)) MB" }
