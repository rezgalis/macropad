<#
.SYNOPSIS
  Make CH55xDuino's sdcc.sh wrapper run under Windows (busybox ash). Safe to run again: a patched copy is left alone.

.DESCRIPTION
  CH55xDuino's MCS51Tools\<version>\wrapper\sdcc.sh uses bash arrays (FILTERED_ARGS=() ... "${FILTERED_ARGS[@]}") when
  it filters the preprocessor arguments. On Windows the wrapper runs under busybox ash, which has no arrays, so every
  compile fails. This rewrites that loop in POSIX sh (rebuilding "$@" with `set --`). While it is there, it also
  stops dropping the argument after -c and -MMD: only -MF takes a value. The original is kept as sdcc.sh.orig.
  Updating the CH55xDuino core installs a fresh sdcc.sh, and build.ps1 runs this script on every build.
#>
param(
    # Arduino data folder; the default is where Arduino IDE 2.x and arduino-cli install cores on Windows.
    [string]$ArduinoData = (Join-Path $env:LOCALAPPDATA 'Arduino15')
)

$ErrorActionPreference = 'Stop'

$Wrappers = Get-ChildItem -Path (Join-Path $ArduinoData 'packages\CH55xDuino\tools\MCS51Tools\*\wrapper\sdcc.sh') -ErrorAction SilentlyContinue
if (-not $Wrappers) {
    Write-Warning "No CH55xDuino sdcc.sh under $ArduinoData. Install the CH55xDuino core first (see README)."
    return
}

$Loop = @'
	# rebuild "$@" without -c, -MMD and "-MF <file>" (POSIX, no arrays: busybox ash on Windows)
	skip_next=0
	for arg do
		shift
		if [ $skip_next -eq 1 ]; then
			skip_next=0
			continue
		fi
		case "$arg" in
			-c|-MMD)
				continue
				;;
			-MF)
				skip_next=1
				continue
				;;
		esac
		set -- "$@" "$arg"
	done
'@
$Loop = ($Loop -replace "`r`n", "`n") + "`n`n"   # the match ends with the blank line before `case "$SRC"`

$Utf8 = New-Object System.Text.UTF8Encoding($false)
foreach ($w in $Wrappers) {
    $text = [IO.File]::ReadAllText($w.FullName, $Utf8)
    if ($text -notmatch 'FILTERED_ARGS') { continue }   # already patched, or a version without the bug

    # The array version runs from "FILTERED_ARGS=()" up to the first "case "$SRC" in" after it.
    $pattern = '(?s)\tFILTERED_ARGS=\(\)\n.*?\n(?=\tcase "\$SRC" in)'
    if ($text -notmatch $pattern) {
        Write-Warning "$($w.FullName) uses FILTERED_ARGS in an unexpected way; not patched."
        continue
    }
    $patched = [regex]::new($pattern).Replace($text, $Loop, 1)
    $patched = $patched.Replace('"${FILTERED_ARGS[@]}"', '"$@"')
    if ($patched -match 'FILTERED_ARGS') {
        Write-Warning "$($w.FullName): FILTERED_ARGS left after patching; not patched."
        continue
    }

    $orig = "$($w.FullName).orig"
    if (-not (Test-Path $orig)) { Copy-Item $w.FullName $orig }
    [IO.File]::WriteAllText($w.FullName, $patched, $Utf8)
    Write-Host "Patched $($w.FullName) (original kept as sdcc.sh.orig)"
}
