# Packs dist\Legendar (made by build.ps1) for the Microsoft Store, which signs it.
# The three values come from Partner Center, Product identity. They are public: every installed app shows them.
param(
    [string] $Name = 'FractaApps.Legendar',
    [string] $Publisher = 'CN=23AF6D99-192D-4B88-9479-8D9E5353A6EA',
    [string] $Display = 'Fracta Apps'
)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\..\..\.."
$kit = (Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Select-Object -Last 1).DirectoryName
$version = [regex]::Match((Get-Content -Raw Cargo.toml), '(?m)^version = "(.+?)"').Groups[1].Value
$dir = 'dist\Store'
if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
Copy-Item -Recurse dist\Legendar $dir
Copy-Item -Recurse packaging\windows\store\images $dir
# The Store asks for permission from the services whose content an app shows, so its version opens files and direct links only.
Remove-Item $dir\bin\yt-dlp.exe
$xml = Get-Content -Raw packaging\windows\store\AppxManifest.xml
foreach ($v in @{ NAME = $Name; PUBLISHER = $Publisher; DISPLAY = $Display; VERSION = $version }.GetEnumerator()) {
    $xml = $xml.Replace("@$($v.Key)@", [Security.SecurityElement]::Escape($v.Value))
}
[IO.File]::WriteAllText((Join-Path (Resolve-Path $dir) 'AppxManifest.xml'), $xml)
& "$kit\makepri.exe" createconfig /cf dist\pri.xml /dq en-US /o | Out-Null
& "$kit\makepri.exe" new /pr $dir /cf dist\pri.xml /of "$dir\resources.pri" /mn "$dir\AppxManifest.xml" /o | Out-Null
if ($LASTEXITCODE) { throw 'makepri failed' }
& "$kit\makeappx.exe" pack /o /d $dir /p "dist\Legendar-$version.msix" | Select-Object -Last 2
if ($LASTEXITCODE) { throw 'makeappx failed' }
