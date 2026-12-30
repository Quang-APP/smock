param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$QaDirectory
)
$ErrorActionPreference = 'Stop'
$Installer = (Resolve-Path $Installer).Path
$QaDirectory = [IO.Path]::GetFullPath($QaDirectory)
New-Item -ItemType Directory -Force $QaDirectory | Out-Null

# GitHub's Windows runner is disposable; use the normal per-user install path.
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\Smock'
$exe = Join-Path $installDir 'smock.exe'
$uninstall = Join-Path $installDir 'uninstall.exe'
$settings = Join-Path $env:APPDATA 'smock\settings.json'
$progress = Join-Path $env:LOCALAPPDATA 'smock\course\progress.json'
$uninstallReg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Smock'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Smock.lnk'
foreach ($path in @($installDir, $settings, $progress, $uninstallReg, $shortcut)) {
    if (Test-Path $path) { throw "Smoke test requires a clean disposable Windows profile: $path" }
}
New-Item -ItemType Directory -Force (Split-Path $settings), (Split-Path $progress) | Out-Null
# Existing settings/course data must survive the install, launch, reinstall and uninstall.
'{"lang":"Vi","dark":false,"calm":true,"press":1.7,"window":[1000,680],"future":42}' | Set-Content -Encoding utf8NoBOM $settings
'{"version":1,"done":{"tablet":20000},"works":7,"width":5.0}' | Set-Content -Encoding utf8NoBOM $progress
$originalSettings = (Get-FileHash $settings).Hash
$originalProgress = (Get-FileHash $progress).Hash

function Invoke-Setup([string]$Path, [int]$ExpectedExit = 0) {
    $p = Start-Process -FilePath $Path -ArgumentList '/S' -PassThru
    if (-not $p.WaitForExit(90000)) {
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
        throw "Installer did not finish within 90 seconds: $Path"
    }
    if ($p.ExitCode -ne $ExpectedExit) { throw "Unexpected installer exit $($p.ExitCode): $Path (expected $ExpectedExit)" }
}
function Assert-Hash([string]$Path, [string]$Expected) {
    if ((Get-FileHash $Path).Hash -ne $Expected) { throw "Unexpected change in $Path" }
}
function Assert-X64([string]$Path) {
    $data = [IO.File]::ReadAllBytes($Path)
    $header = [BitConverter]::ToInt32($data, 0x3c)
    if ([BitConverter]::ToUInt32($data, $header) -ne 0x4550 -or
        [BitConverter]::ToUInt16($data, $header + 4) -ne 0x8664) { throw "Not a native x64 PE: $Path" }
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SmockWinQa {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    public static extern IntPtr LoadLibraryEx(string file, IntPtr reserved, uint flags);
    [DllImport("kernel32.dll", SetLastError=true)]
    public static extern IntPtr FindResource(IntPtr module, IntPtr name, IntPtr type);
    [DllImport("kernel32.dll", SetLastError=true)]
    public static extern bool FreeLibrary(IntPtr module);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
}
'@
function Assert-Resources([string]$Path) {
    $module = [SmockWinQa]::LoadLibraryEx($Path, [IntPtr]::Zero, 2)
    if ($module -eq [IntPtr]::Zero) { throw "Cannot inspect app resources: $Path" }
    try {
        # RT_GROUP_ICON (14), RT_VERSION (16), RT_MANIFEST (24) all have ID 1.
        foreach ($type in @(14,16,24)) {
            if ([SmockWinQa]::FindResource($module, [IntPtr]1, [IntPtr]$type) -eq [IntPtr]::Zero) {
                throw "Missing native resource type $type in $Path"
            }
        }
    } finally { [void][SmockWinQa]::FreeLibrary($module) }
}
function Assert-Installation {
    foreach ($path in @($exe, $uninstall, $shortcut, (Join-Path $installDir 'licenses.txt'))) {
        if (-not (Test-Path $path)) { throw "Missing installed file: $path" }
    }
    Assert-X64 $exe
    Assert-Resources $exe
    if ((Get-Item $exe).VersionInfo.FileVersion -ne $Version) { throw 'Native executable version mismatch' }
    $reg = Get-ItemProperty $uninstallReg
    if ($reg.DisplayVersion -ne $Version -or $reg.DisplayName -ne 'Smock') { throw 'Uninstall metadata mismatch' }
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    if ($link.TargetPath -ne $exe) { throw 'Start menu link points at the wrong executable' }
}
function Capture-Window([Diagnostics.Process]$Process, [string]$Name) {
    # Desktop capture is best effort on a virtual runner; the actual first-present
    # marker and normal process exit are mandatory, even if the desktop is hidden.
    try {
        $Process.Refresh()
        $hwnd = $Process.MainWindowHandle
        $rect = New-Object SmockWinQa+RECT
        if ($hwnd -eq [IntPtr]::Zero -or -not [SmockWinQa]::IsWindowVisible($hwnd) -or
            -not [SmockWinQa]::GetWindowRect($hwnd, [ref]$rect)) { throw 'Window is not visible' }
        [void][SmockWinQa]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 500
        Add-Type -AssemblyName System.Drawing
        $width = $rect.Right - $rect.Left
        $height = $rect.Bottom - $rect.Top
        if ($width -lt 100 -or $height -lt 100) { throw 'Window geometry invalid' }
        $bitmap = [Drawing.Bitmap]::new($width, $height)
        try {
            $graphics = [Drawing.Graphics]::FromImage($bitmap)
            try { $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size) }
            finally { $graphics.Dispose() }
            $bitmap.Save((Join-Path $QaDirectory "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
        } finally { $bitmap.Dispose() }
    } catch { Write-Warning "Native desktop screenshot unavailable: $_" }
}

function Start-RenderedApp([string]$Label) {
    $env:SMOCK_BACKEND = 'dx12'
    $env:SMOCK_STATS = Join-Path $QaDirectory "$Label-stats.txt"
    $p = Start-Process -FilePath $exe -RedirectStandardError (Join-Path $QaDirectory "$Label-gpu.log") -PassThru
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(90)
        do {
            Start-Sleep -Milliseconds 200
            $p.Refresh()
            if ($p.HasExited) { throw "Smock exited before its first render (exit $($p.ExitCode))" }
            $rendered = (Test-Path $env:SMOCK_STATS) -and ((Get-Content $env:SMOCK_STATS -Raw) -match '^first picture [0-9]+ ms')
            if ($rendered -and $p.MainWindowHandle -ne [IntPtr]::Zero) { break }
        } while ([DateTime]::UtcNow -lt $deadline)
        if (-not $rendered -or $p.MainWindowHandle -eq [IntPtr]::Zero) { throw 'No real first-render marker and native window within 90 seconds' }
        Capture-Window $p $Label
        return $p
    } catch {
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
        throw
    }
}
function Close-RenderedApp([Diagnostics.Process]$Process) {
    if (-not $Process.CloseMainWindow()) { throw 'Cannot close native Smock window' }
    if (-not $Process.WaitForExit(20000)) { throw 'Smock failed to close normally' }
    if ($Process.ExitCode -ne 0) { throw "Smock exit $($Process.ExitCode)" }
}
function Assert-Preferences {
    $prefs = Get-Content $settings -Raw | ConvertFrom-Json
    if ($prefs.lang -ne 'Vi' -or $prefs.dark -ne $false -or $prefs.calm -ne $true -or
        $prefs.press -ne 1.7 -or $prefs.future -ne 42) { throw 'Existing preferences lost after native launch' }
    Assert-Hash $progress $originalProgress
}

$app = $null
try {
    Invoke-Setup $Installer
    Assert-Installation
    Assert-Hash $settings $originalSettings
    Assert-Hash $progress $originalProgress

    $app = Start-RenderedApp 'installed'
    # An in-use program must not be overwritten by a silent upgrade.
    $exeHash = (Get-FileHash $exe).Hash
    Invoke-Setup $Installer 2
    Assert-Hash $exe $exeHash
    Close-RenderedApp $app
    $app = $null
    Assert-Preferences

    $savedSettings = (Get-FileHash $settings).Hash
    Invoke-Setup $Installer
    Assert-Installation
    Assert-Hash $settings $savedSettings
    Assert-Hash $progress $originalProgress

    $app = Start-RenderedApp 'reinstalled'
    Close-RenderedApp $app
    $app = $null
    Assert-Preferences
    $savedSettings = (Get-FileHash $settings).Hash

    Invoke-Setup $uninstall
    # NSIS runs its uninstaller from a temporary copy; wait for that child to
    # finish removing registered files rather than trusting parent exit alone.
    $deadline = [DateTime]::UtcNow.AddSeconds(45)
    while (((Test-Path $exe) -or (Test-Path $uninstallReg) -or (Test-Path $shortcut)) -and
           [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 200 }
    foreach ($path in @($exe, $uninstallReg, $shortcut)) {
        if (Test-Path $path) { throw "Uninstall did not remove $path" }
    }
    Assert-Hash $settings $savedSettings
    Assert-Hash $progress $originalProgress
    'Native x64 install, embedded icon/version/manifest, first present, running-app upgrade refusal, reinstall, launch and profile-preserving uninstall passed.' |
        Tee-Object -FilePath (Join-Path $QaDirectory 'result.txt')
} finally {
    if ($null -ne $app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
}
