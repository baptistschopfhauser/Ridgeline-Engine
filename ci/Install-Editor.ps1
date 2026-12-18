# Build the Windows editor and update the stable EXE beside an existing project.
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $Workspace
)

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This installer targets Windows.' }
$root = (Get-Item -LiteralPath $Workspace -Force).FullName
if (!(Test-Path -LiteralPath (Join-Path $root 'project-data\scene.json') -PathType Leaf) -or
    (Test-Path -LiteralPath (Join-Path $root 'player.mode'))) {
    throw 'Choose an editor workspace containing project-data\scene.json, outside a player build.'
}

$repo = Split-Path -Parent $PSScriptRoot
$target = Join-Path $repo 'target'
$release = Join-Path $target 'release\openworld-engine.exe'
$editor = Join-Path $root 'Ridgeline.exe'
$archive = Join-Path $root 'Archive\Editors'
Push-Location -LiteralPath $repo
try {
    cargo build --workspace --release --frozen --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'The build failed. The installed editor is unchanged.' }
} finally {
    Pop-Location
}

$hash = (Get-FileHash -LiteralPath $release -Algorithm SHA256).Hash
$hasEditor = Test-Path -LiteralPath $editor -PathType Leaf
if ($hasEditor) {
    $previous = (Get-FileHash -LiteralPath $editor -Algorithm SHA256).Hash
    if ($hash -eq $previous) {
        Write-Output "Already current: $editor"
        return
    }
}

# Stage on the destination volume. Never install sample data or replace a scene.
$staged = Join-Path $root ("Ridgeline-{0}.tmp" -f [guid]::NewGuid().ToString('N'))
try {
    [IO.File]::Copy($release, $staged, $false)
    if ((Get-FileHash -LiteralPath $staged -Algorithm SHA256).Hash -ne $hash) {
        throw 'Staged editor checksum mismatch.'
    }
    if ($hasEditor) {
        [IO.Directory]::CreateDirectory($archive) | Out-Null
        $backup = Get-ChildItem -LiteralPath $archive -File -Filter 'Ridgeline*.exe' |
            Where-Object { (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash -eq $previous } |
            Select-Object -First 1
        if (!$backup) {
            $name = 'Ridgeline-{0}-{1}.exe' -f (Get-Date -Format 'yyyyMMdd-HHmmss'), $previous.Substring(0,12)
            $path = Join-Path $archive $name
            [IO.File]::Copy($editor, $path, $false)
            if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $previous) {
                throw 'Archived editor checksum mismatch.'
            }
        }
        [IO.File]::Replace($staged, $editor, [System.Management.Automation.Language.NullString]::Value)
    } else {
        [IO.File]::Move($staged, $editor)
    }
    Write-Output "Installed $editor  SHA256 $hash"
} finally {
    if (Test-Path -LiteralPath $staged -PathType Leaf) {
        Remove-Item -LiteralPath $staged
    }
}
