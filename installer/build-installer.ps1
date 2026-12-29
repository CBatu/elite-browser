$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$distDir = Join-Path $projectRoot 'dist'
$scriptPath = Join-Path $PSScriptRoot 'EliteBrowser.iss'
$toolRoot = Join-Path $projectRoot 'tools\inno-setup'
$portableCompilerDir = Join-Path $toolRoot 'portable'
$downloadedInstaller = Join-Path $toolRoot 'innosetup-7.1.1-x64.exe'
$downloadUrl = 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe'
# SHA-256 from the official Inno Setup release signature file.
$expectedInstallerHash = '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0'

$compilerCandidates = @(
    (Join-Path $portableCompilerDir 'ISCC.exe'),
    (Join-Path $projectRoot 'tools\inno-setup\ISCC.exe'),
    (Join-Path $env:ProgramFiles 'Inno Setup 7\ISCC.exe'),
    (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe'),
    (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
)
$compiler = $compilerCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $compiler) {
    $command = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($command) { $compiler = $command.Source }
}
if (-not $compiler) {
    New-Item -ItemType Directory -Path $toolRoot -Force | Out-Null
    if (-not (Test-Path -LiteralPath $downloadedInstaller)) {
        [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -Uri $downloadUrl -OutFile $downloadedInstaller -UseBasicParsing
    }

    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    try {
        $stream = [System.IO.File]::OpenRead($downloadedInstaller)
        try {
            $actualInstallerHash = ([BitConverter]::ToString($sha256.ComputeHash($stream))).Replace('-', '').ToLowerInvariant()
        }
        finally {
            $stream.Dispose()
        }
    }
    finally {
        $sha256.Dispose()
    }

    if ($actualInstallerHash -ne $expectedInstallerHash) {
        Remove-Item -LiteralPath $downloadedInstaller -Force -ErrorAction SilentlyContinue
        throw 'İndirilen Inno Setup dosyasının SHA-256 değeri yayıncının resmî değerine uymuyor; dosya çalıştırılmadı.'
    }

    $installLog = Join-Path $toolRoot 'install.log'
    $arguments = @(
        '/PORTABLE=1',
        '/SILENT',
        '/CURRENTUSER',
        "/DIR=`"$portableCompilerDir`"",
        "/LOG=`"$installLog`""
    )
    $toolInstall = Start-Process -FilePath $downloadedInstaller -ArgumentList $arguments -Wait -PassThru -WindowStyle Hidden
    Remove-Item -LiteralPath $downloadedInstaller -Force -ErrorAction SilentlyContinue
    if ($toolInstall.ExitCode -ne 0) {
        throw "Inno Setup kurulumu başarısız oldu (kod $($toolInstall.ExitCode)). Ayrıntı: $installLog"
    }

    $compiler = Join-Path $portableCompilerDir 'ISCC.exe'
    if (-not (Test-Path -LiteralPath $compiler)) {
        throw "Inno Setup Compiler kurulumu tamamlanmadı: $compiler"
    }
}

Push-Location $projectRoot
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release başarısız oldu (kod $LASTEXITCODE)." }
}
finally {
    Pop-Location
}

New-Item -ItemType Directory -Path $distDir -Force | Out-Null
& $compiler $scriptPath
if ($LASTEXITCODE -ne 0) { throw "Inno Setup başarısız oldu (kod $LASTEXITCODE)." }

$outputExe = Join-Path $distDir 'EliteBrowserSetup.exe'
if (-not (Test-Path -LiteralPath $outputExe)) { throw "Kurulum dosyası oluşmadı: $outputExe" }
Write-Host "Kurulum dosyası hazır: $outputExe"
