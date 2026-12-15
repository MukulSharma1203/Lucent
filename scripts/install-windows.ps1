$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot

Push-Location $ProjectRoot

try {
    cargo build --release --workspace

    if ($LASTEXITCODE -ne 0) {
        throw "Lucent build failed."
    }

    $InstallDir = Join-Path $env:LOCALAPPDATA "Programs\Lucent"

    New-Item `
        -ItemType Directory `
        -Path $InstallDir `
        -Force | Out-Null

    Get-Process `
        -Name "lucent-hotkey" `
        -ErrorAction SilentlyContinue |
        Stop-Process

    foreach ($Name in @(
        "lucent.exe",
        "lucent-settings.exe",
        "lucent-hotkey.exe"
    )) {
        $Source = Join-Path "target\release" $Name

        if (-not (Test-Path $Source)) {
            throw "Missing executable: $Name"
        }

        Copy-Item `
            $Source `
            (Join-Path $InstallDir $Name) `
            -Force
    }

    $Shell = New-Object -ComObject WScript.Shell

    $StartupDir = [Environment]::GetFolderPath("Startup")

    $StartupLink = $Shell.CreateShortcut(
        (Join-Path $StartupDir "Lucent.lnk")
    )

    $StartupLink.TargetPath = Join-Path `
        $InstallDir `
        "lucent-hotkey.exe"

    $StartupLink.WorkingDirectory = $InstallDir

    $StartupLink.Save()

    $ProgramsDir = [Environment]::GetFolderPath("Programs")

    $SettingsLink = $Shell.CreateShortcut(
        (Join-Path $ProgramsDir "Lucent Settings.lnk")
    )

    $SettingsLink.TargetPath = Join-Path `
        $InstallDir `
        "lucent-settings.exe"

    $SettingsLink.WorkingDirectory = $InstallDir

    $SettingsLink.Save()

    Start-Process (
        Join-Path $InstallDir "lucent-hotkey.exe"
    )

    Write-Host ""
    Write-Host "Lucent installed successfully." `
        -ForegroundColor Green

    Write-Host "Press Alt + Space to open Lucent."
    Write-Host "Lucent will start automatically at login."
}
finally {
    Pop-Location
}