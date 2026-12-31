# Installs the built installer as a user would, exports and plays a video, takes pictures in target\screens and uninstalls.
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\..\.."
$screens = New-Item -Force -ItemType Directory target\screens
$app = "$env:LOCALAPPDATA\Programs\Legendar"
$setup = (Get-ChildItem dist\Legendar-Setup-*.exe).FullName
$p = Start-Process -Wait -PassThru $setup '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS=path', "/LOG=$screens\install.txt"
if ($p.ExitCode) { throw "the installer ended with $($p.ExitCode)" }
# Only what came in the installer, and what every Windows has.
$env:PATH = "$app;$env:SystemRoot\System32;$env:SystemRoot"

$version = legendar --version
if ($version -notmatch '^legendar \d') { throw "unexpected version: $version" }
$time = Measure-Command { legendar --to pt-BR --export "$env:TEMP\pt.srt" tests\data\fr.mkv | Out-Host }
$srt = Get-Content -Raw -Encoding utf8 "$env:TEMP\pt.srt"
if ($LASTEXITCODE -or $srt -notmatch 'acidente') { throw "bad subtitles: $srt" }
"exported in $([math]::Round($time.TotalSeconds, 1)) s"

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Picture($name) {
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $i = New-Object Drawing.Bitmap $b.Width, $b.Height
    [Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $i.Save("$screens\$name.png")
}
$child = Start-Process -PassThru "$app\legendar.exe"
Start-Sleep 6; Picture 'empty'
if (-not (Get-Process mpv -ErrorAction SilentlyContinue)) { throw 'no window' }
(Get-Process mpv).CloseMainWindow() | Out-Null
if (-not $child.WaitForExit(10000)) { throw 'did not close with its window' }
$video = "$env:TEMP\demo.mp4"
& "$app\bin\ffmpeg.exe" -v error -y -f lavfi -i 'testsrc2=s=1280x720:r=25' -i tests\data\fr.mkv -map 0:v -map 1:a -shortest -c:v libx264 -preset ultrafast -c:a aac $video
$child = Start-Process -PassThru "$app\legendar.exe" '--to', 'pt-BR', "`"$video`"", '--', '--ao=null'
foreach ($n in 1..4) { Start-Sleep 3; Picture "play$n" }
Get-Process | Where-Object MainWindowTitle | Select-Object Name, MainWindowTitle | Out-Host
(Get-Process mpv).CloseMainWindow() | Out-Null
if (-not $child.WaitForExit(10000)) { throw 'did not close with its window' }
if (Get-ChildItem $env:TEMP -Filter 'legendar-*' -Directory) { throw 'temporary files left behind' }

$p = Start-Process -Wait -PassThru "$app\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES'
Start-Sleep 3
if (Test-Path "$app\legendar.exe") { throw 'still installed' }
if ((Get-ItemProperty HKCU:\Environment).Path -match 'Legendar') { throw 'still in PATH' }
'installed, used and uninstalled'
