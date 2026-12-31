# Installs Legendar on Windows for the current user, without an administrator:
#   irm https://raw.githubusercontent.com/lamarksribeiro/legendar/main/scripts/install.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # the progress bar makes the download many times slower
    [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
    $pt = (Get-UICulture).Name -like 'pt*'
    if (-not [Environment]::Is64BitOperatingSystem) { throw $(if ($pt) { 'O Legendar precisa de um Windows de 64 bits.' } else { 'Legendar needs a 64-bit Windows.' }) }
    $url = 'https://github.com/lamarksribeiro/legendar/releases/latest/download/Legendar-Setup.exe'
    $dir = Join-Path $env:TEMP "legendar-$([guid]::NewGuid())"
    New-Item -ItemType Directory $dir | Out-Null
    try {
        $setup = Join-Path $dir 'Legendar-Setup.exe'
        Write-Host $(if ($pt) { 'Baixando o Legendar (103 MB)...' } else { 'Downloading Legendar (103 MB)...' })
        Invoke-WebRequest -UseBasicParsing $url -OutFile $setup
        Invoke-WebRequest -UseBasicParsing "$url.sha256" -OutFile "$setup.sha256"
        $expected = (Get-Content "$setup.sha256" -Raw).Trim().Split(' ')[0]
        if ((Get-FileHash $setup -Algorithm SHA256).Hash -ne $expected) { throw $(if ($pt) { 'O arquivo chegou diferente do publicado. Tente de novo.' } else { 'The file differs from the published one. Try again.' }) }
        Write-Host $(if ($pt) { 'Instalando...' } else { 'Installing...' })
        $p = Start-Process -Wait -PassThru $setup '/SILENT', '/NORESTART'
        if ($p.ExitCode) { throw $(if ($pt) { "O instalador terminou com o codigo $($p.ExitCode)." } else { "The installer ended with code $($p.ExitCode)." }) }
        Write-Host $(if ($pt) { 'Pronto. O Legendar esta no menu Iniciar.' } else { 'Done. Legendar is in the Start menu.' })
    } finally { Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue }
}
