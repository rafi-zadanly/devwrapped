# Install the latest devwrapped release on Windows.
#
#   irm https://raw.githubusercontent.com/rafi-zadanly/devwrapped/main/install.ps1 | iex
#
# Set $env:DEVWRAPPED_INSTALL_DIR to choose the folder
# (default: %LOCALAPPDATA%\Programs\devwrapped).
$ErrorActionPreference = 'Stop'

$repo = 'rafi-zadanly/devwrapped'
$dir = if ($env:DEVWRAPPED_INSTALL_DIR) { $env:DEVWRAPPED_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\devwrapped' }
$name = 'devwrapped-x86_64-pc-windows-msvc'
$url = "https://github.com/$repo/releases/latest/download"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null

try {
    Write-Host "Downloading $name.zip..."
    Invoke-WebRequest "$url/$name.zip" -OutFile "$tmp\$name.zip" -UseBasicParsing
    Invoke-WebRequest "$url/SHA256SUMS" -OutFile "$tmp\SHA256SUMS" -UseBasicParsing

    $line = Get-Content "$tmp\SHA256SUMS" | Where-Object { $_ -match " $name\.zip$" }
    $expected = ($line -split ' ')[0]
    $actual = (Get-FileHash "$tmp\$name.zip" -Algorithm SHA256).Hash
    if (-not $expected -or $expected -ne $actual) { throw "checksum mismatch for $name.zip" }

    Expand-Archive "$tmp\$name.zip" -DestinationPath $tmp
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Copy-Item "$tmp\$name\devwrapped.exe" $dir -Force
    Write-Host "Installed devwrapped to $dir\devwrapped.exe"

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($userPath -split ';') -notcontains $dir) {
        [Environment]::SetEnvironmentVariable('Path', "$userPath;$dir", 'User')
        Write-Host "Added $dir to your PATH. Open a new terminal, then run: devwrapped"
    } else {
        Write-Host 'Run: devwrapped'
    }
} finally {
    Remove-Item -Recurse -Force $tmp
}
