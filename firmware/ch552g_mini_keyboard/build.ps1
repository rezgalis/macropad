<#
.SYNOPSIS
  Compile (and optionally upload) the CH552G macropad firmware with the arduino-cli bundled in Arduino IDE.

.PARAMETER Keys
  Number of keys on the pad, 1..6. Overrides NUM_KEYS in board.h (default there: 6).

.PARAMETER Rainbow
  1 = LEDs show a rainbow while no app is connected, 0 = dark. Overrides FALLBACK_RAINBOW in board.h.

.PARAMETER Hex
  Upload this prebuilt firmware (a .hex from a GitHub release) instead of compiling. Implies -Upload.

.EXAMPLE
  .\build.ps1                       # compile with the settings in board.h
  .\build.ps1 -Keys 3               # compile for the 3-key pad
  .\build.ps1 -Keys 6 -Rainbow 0    # 6 keys, dark LEDs when no app is connected
  .\build.ps1 -Upload               # compile, then wait for the bootloader device and upload
  .\build.ps1 -Hex macropad-fw-6key.hex   # upload a release build, no compiling
#>
param(
    [switch]$Upload,
    [ValidateRange(1, 6)][int]$Keys,
    [ValidateSet(0, 1)][int]$Rainbow,
    [string]$Hex
)

$ErrorActionPreference = 'Stop'

$Fqbn       = 'CH55xDuino:mcs51:ch552:usb_settings=user148,clock=16internal,bootloader_pin=p36,upload_method=usb'
$IdeCli     = Join-Path $env:LOCALAPPDATA 'Programs\Arduino IDE\resources\app\lib\backend\resources\arduino-cli.exe'
$IdeConfig  = Join-Path $env:USERPROFILE '.arduinoIDE\arduino-cli.yaml'
$Sketch     = $PSScriptRoot
$BuildDir   = Join-Path $PSScriptRoot 'build'

# The arduino-cli bundled with Arduino IDE 2.x (with the IDE's settings), else one on PATH.
$CliArgs = @()
if (Test-Path $IdeCli) {
    $Cli = $IdeCli
    if (Test-Path $IdeConfig) { $CliArgs = @('--config-file', $IdeConfig) }
} elseif (Get-Command arduino-cli -ErrorAction SilentlyContinue) {
    $Cli = (Get-Command arduino-cli).Source
} else {
    throw 'arduino-cli not found: install Arduino IDE 2.x or arduino-cli (see README)'
}

# CH55xDuino's sdcc.sh needs a fix to run on Windows; the script leaves a fixed copy alone.
& (Join-Path $PSScriptRoot 'tools\patch-sdcc.ps1')

# Only what is given overrides board.h
$Defines = @()
if ($PSBoundParameters.ContainsKey('Keys'))    { $Defines += "-DNUM_KEYS=$Keys" }
if ($PSBoundParameters.ContainsKey('Rainbow')) { $Defines += "-DFALLBACK_RAINBOW=$Rainbow" }
# (not build.extra_flags: the board option sets that, and this would replace it)
$Extra = @()
if ($Defines) {
    $Flags = $Defines -join ' '
    $Extra = @('--build-property', "compiler.c.extra_flags=$Flags", '--build-property', "compiler.cpp.extra_flags=$Flags")
}

if ($Hex) {
    # The upload recipe expects <sketch>.ino.hex in the input folder.
    $Upload = $true
    if (-not (Test-Path $Hex)) { throw "$Hex not found" }
    $InputDir = Join-Path $PSScriptRoot 'build-hex'
    New-Item -ItemType Directory -Force $InputDir | Out-Null
    Copy-Item $Hex (Join-Path $InputDir 'ch552g_mini_keyboard.ino.hex') -Force
} else {
    $InputDir = $BuildDir
    & $Cli @CliArgs compile --fqbn $Fqbn --build-path $BuildDir @Extra $Sketch
    if ($LASTEXITCODE -ne 0) { throw "Compile failed ($LASTEXITCODE)" }
}

if ($Upload) {
    # The bootloader (USB 4348:55E0) only listens for ~2 s, so wait for it to appear first.
    Write-Host 'Waiting for CH552 bootloader (4348:55E0)... hold the encoder while plugging in (6-key pad: bridge SW2, or hold key 4).'
    while (-not (Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue |
                 Where-Object { $_.InstanceId -like 'USB\VID_4348&PID_55E0*' })) {
        Start-Sleep -Milliseconds 200
    }
    & $Cli @CliArgs upload --fqbn $Fqbn --input-dir $InputDir $Sketch
    if ($LASTEXITCODE -ne 0) { throw "Upload failed ($LASTEXITCODE)" }
}
