<#
.SYNOPSIS
    Builds a full AfterDesk release: the app, the updater, the uninstaller, the release
    zip and the offline installer.

.DESCRIPTION
    The version comes from AfterDesk/Cargo.toml. Everything goes under build/:

      build/AfterDesk-v<version>/          AfterDesk.exe, Updater.exe, Uninstaller.exe
      build/pkg/AfterDesk-v<version>.zip   those three at the zip's root (the GitHub
                                             release asset the updater installs)
      build/installer/DDLC-AfterDesk-Installer-v<version>-win-x64.exe

    The zip is also copied to Installer/Resources/Private/AfterDesk.zip, which the
    installer embeds.

    Needs cargo (Rust, MSVC toolchain) and the .NET 10 SDK. The same script runs in
    GitHub Actions (.github/workflows/release.yml).

.EXAMPLE
    .\scripts\build.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
$buildRoot = Join-Path $repo "build"

function Write-Step([string]$message) {
    Write-Host ""
    Write-Host "==> $message" -ForegroundColor Cyan
}

# Runs a native command and stops the script if it fails. Its output goes to the console,
# not into the calling function's return value.
function Invoke-Native([string]$exe, [string[]]$arguments) {
    & $exe @arguments | Out-Host
    if ($LASTEXITCODE -ne 0) {
        throw "$([IO.Path]::GetFileName($exe)) failed with exit code $LASTEXITCODE"
    }
}

function Get-CargoVersion([string]$manifest) {
    $match = Select-String -Path $manifest -Pattern '^\s*version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $match) {
        throw "No version found in $manifest"
    }
    return $match.Matches[0].Groups[1].Value
}

# Builds a Rust crate in release mode. It runs inside the crate's folder so its
# .cargo/config.toml (static C runtime) applies.
function Build-Crate([string]$folder, [string]$exeName, [string]$destination) {
    Push-Location (Join-Path $repo $folder)
    try {
        Invoke-Native "cargo" @("build", "--release")
    }
    finally {
        Pop-Location
    }
    Copy-Item (Join-Path $repo "$folder\target\release\$exeName") $destination -Force
}

# Publishes a .NET project as one self-contained win-x64 exe and returns its path.
function Publish-DotNet([string]$project, [string]$exeName, [string]$compress = "true") {
    $publishDir = Join-Path $buildRoot "publish\$([IO.Path]::GetFileNameWithoutExtension($project))"
    if (Test-Path $publishDir) {
        Remove-Item $publishDir -Recurse -Force
    }

    Invoke-Native "dotnet" @(
        "publish",
        (Join-Path $repo $project),
        "--nologo",
        "--configuration", "Release",
        "--runtime", "win-x64",
        "--self-contained", "true",
        "--output", $publishDir,
        "-p:PublishSingleFile=true",
        "-p:EnableCompressionInSingleFile=$compress",
        "-p:IncludeNativeLibrariesForSelfExtract=true",
        "-p:PublishReadyToRun=false"
    )

    $exe = Join-Path $publishDir $exeName
    if (-not (Test-Path $exe)) {
        throw "Publishing $project did not produce $exeName"
    }
    $extra = Get-ChildItem $publishDir -File | Where-Object { $_.Extension -ne ".pdb" -and $_.Name -ne $exeName }
    if ($extra) {
        Write-Warning "$exeName is not a single file; also published: $($extra.Name -join ', ')"
    }
    return $exe
}

$version = Get-CargoVersion (Join-Path $repo "AfterDesk\Cargo.toml")
$updaterVersion = Get-CargoVersion (Join-Path $repo "Updater\Cargo.toml")
if ($updaterVersion -ne $version) {
    Write-Warning "Updater version ($updaterVersion) differs from AfterDesk ($version)."
}

$name = "AfterDesk-v$version"
$stage = Join-Path $buildRoot $name
$pkgDir = Join-Path $buildRoot "pkg"
$installerDir = Join-Path $buildRoot "installer"
$zip = Join-Path $pkgDir "$name.zip"
$payload = Join-Path $repo "Installer\Resources\Private\AfterDesk.zip"
$installerOut = Join-Path $installerDir "DDLC-AfterDesk-Installer-v$version-win-x64.exe"

Write-Host "Building AfterDesk $version"

if (Test-Path $stage) {
    Remove-Item $stage -Recurse -Force
}
New-Item -ItemType Directory -Force $stage, $pkgDir, $installerDir | Out-Null

Write-Step "1/6 Building AfterDesk"
Build-Crate "AfterDesk" "AfterDesk.exe" (Join-Path $stage "AfterDesk.exe")

Write-Step "2/6 Building Updater"
Build-Crate "Updater" "Updater.exe" (Join-Path $stage "Updater.exe")

Write-Step "3/6 Publishing Uninstaller"
# Uncompressed: compressed, it gets the update zips flagged by Bkav.
$uninstaller = Publish-DotNet "Uninstaller\Uninstaller.csproj" "Uninstaller.exe" -compress "false"
Copy-Item $uninstaller (Join-Path $stage "Uninstaller.exe") -Force

Write-Step "4/6 Zipping $name.zip"
if (Test-Path $zip) {
    Remove-Item $zip -Force
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
# includeBaseDirectory = false: the exes sit at the zip's root, with no folder around them.
[IO.Compression.ZipFile]::CreateFromDirectory(
    $stage, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)

$entries = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    $names = @($entries.Entries | ForEach-Object { $_.FullName }) | Sort-Object
}
finally {
    $entries.Dispose()
}
$expected = @("AfterDesk.exe", "Uninstaller.exe", "Updater.exe")
if (Compare-Object $names $expected) {
    throw "Unexpected zip contents: $($names -join ', ')"
}

# The updater in 4.x only takes a package under the old name, with the app under it. Stable
# releases carry one, so those installs can move on.
if (-not $version.Contains("-")) {
    $bridge = Join-Path $buildRoot "bridge"
    if (Test-Path $bridge) {
        Remove-Item $bridge -Recurse -Force
    }
    New-Item -ItemType Directory -Force $bridge | Out-Null
    Copy-Item (Join-Path $stage "*.exe") $bridge
    Move-Item (Join-Path $bridge "AfterDesk.exe") (Join-Path $bridge "DDLCDesktop.exe")
    $bridgeZip = Join-Path $pkgDir "DDLCDesktop-v$version.zip"
    if (Test-Path $bridgeZip) {
        Remove-Item $bridgeZip -Force
    }
    [IO.Compression.ZipFile]::CreateFromDirectory(
        $bridge, $bridgeZip, [IO.Compression.CompressionLevel]::Optimal, $false)
    Remove-Item $bridge -Recurse -Force
}

Write-Step "5/6 Updating the installer payload"
New-Item -ItemType Directory -Force (Split-Path -Parent $payload) | Out-Null
Copy-Item $zip $payload -Force

Write-Step "6/6 Publishing Installer"
$installer = Publish-DotNet "Installer\Installer.csproj" "Installer.exe"
Copy-Item $installer $installerOut -Force

Remove-Item (Join-Path $buildRoot "publish") -Recurse -Force -ErrorAction SilentlyContinue

Write-Host ""
Write-Host "Done:" -ForegroundColor Green
foreach ($file in @($zip, $installerOut)) {
    $size = (Get-Item $file).Length / 1MB
    Write-Host ("  {0} ({1:N1} MB)" -f $file, $size)
}
