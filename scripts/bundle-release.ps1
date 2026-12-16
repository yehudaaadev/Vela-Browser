<#
.SYNOPSIS
Builds Vela in release mode with the Windows CEF sandbox enabled and creates a
runnable bundle at target\release\bundle\vela.exe (bootstrap.exe + oxyn-app.dll).
#>
param(
    [switch]$DebugProfile,
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$profileDir = if ($DebugProfile) { "debug" } else { "release" }
if (-not $OutDir) {
    $OutDir = Join-Path $repoRoot "target\$profileDir\bundle"
}

$buildArgs = @("build", "-p", "oxyn-app", "--lib")
if (-not $DebugProfile) {
    $buildArgs += "--release"
}

Write-Host "Building oxyn-app cdylib ($profileDir, sandbox enabled)..."
Push-Location $repoRoot
try {
    & cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
    $stdioArgs = @("build", "-p", "oxyn-mcp-stdio")
    if (-not $DebugProfile) { $stdioArgs += "--release" }
    & cargo @stdioArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build oxyn-mcp-stdio failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}

$targetDir = Join-Path $repoRoot "target\$profileDir"
$cefDir = if ($env:CEF_PATH -and (Test-Path $env:CEF_PATH)) {
    $env:CEF_PATH
} else {
    $targetDir
}

$bootstrap = Join-Path $cefDir "bootstrap.exe"
if (-not (Test-Path $bootstrap)) {
    throw "bootstrap.exe not found in $cefDir"
}

$dllSrc = Join-Path $targetDir "oxyn_app.dll"
if (-not (Test-Path $dllSrc)) {
    throw "oxyn_app.dll not found in $targetDir"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# Copy CEF runtime files (DLLs, .pak, .dat, .bin) excluding standalone .exe helpers.
Get-ChildItem $cefDir -File | Where-Object { $_.Extension -ne ".exe" } | ForEach-Object {
    Copy-Item $_.FullName -Destination (Join-Path $OutDir $_.Name) -Force
}
$localesSrc = Join-Path $cefDir "locales"
if (Test-Path $localesSrc) {
    $localesDst = Join-Path $OutDir "locales"
    New-Item -ItemType Directory -Force -Path $localesDst | Out-Null
    Copy-Item (Join-Path $localesSrc "*") -Destination $localesDst -Force
}

$velaExe = Join-Path $OutDir "vela.exe"
Copy-Item $bootstrap -Destination $velaExe -Force
Copy-Item $dllSrc -Destination (Join-Path $OutDir "vela.dll") -Force
Copy-Item $dllSrc -Destination (Join-Path $OutDir "oxyn-app.dll") -Force
$stdioSrc = Join-Path $targetDir "oxyn-mcp-stdio.exe"
if (Test-Path $stdioSrc) {
    Copy-Item $stdioSrc -Destination (Join-Path $OutDir "oxyn-mcp-stdio.exe") -Force
}
Copy-Item (Join-Path $repoRoot "crates\oxyn-app\oxyn-app.exe.manifest") `
    -Destination (Join-Path $OutDir "vela.exe.manifest") -Force
$icoSrc = Join-Path $repoRoot "branding\icons\favicon.ico"
if (-not (Test-Path $icoSrc)) {
    $icoSrc = Join-Path $repoRoot "assets\branding\oxyn.ico"
}
if (Test-Path $icoSrc) {
    Copy-Item $icoSrc -Destination (Join-Path $OutDir "vela.ico") -Force
    Copy-Item $icoSrc -Destination (Join-Path $OutDir "oxyn.ico") -Force
    Add-Type -TypeDefinition @"
using System;
using System.IO;
using System.Runtime.InteropServices;

public static class PeIconUpdater {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr LoadLibraryExW(string lpFileName, IntPtr hFile, uint dwFlags);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool FreeLibrary(IntPtr hModule);
    delegate bool EnumResNameProc(IntPtr hModule, IntPtr lpszType, IntPtr lpszName, IntPtr lParam);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool EnumResourceNamesW(IntPtr hModule, IntPtr lpszType, EnumResNameProc lpEnumFunc, IntPtr lParam);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr BeginUpdateResourceW(string pFileName, bool bDeleteExistingResources);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool UpdateResourceW(IntPtr hUpdate, IntPtr lpType, IntPtr lpName, ushort wLanguage, byte[] lpData, uint cbData);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EndUpdateResourceW(IntPtr hUpdate, bool fDiscard);

    public static void SetExeIcon(string exePath, string icoPath) {
        byte[] ico = File.ReadAllBytes(icoPath);
        int count = BitConverter.ToUInt16(ico, 4);
        if (count <= 0) return;

        IntPtr groupName = (IntPtr)1;
        IntPtr hMod = LoadLibraryExW(exePath, IntPtr.Zero, 0x00000002);
        if (hMod != IntPtr.Zero) {
            bool found = false;
            EnumResourceNamesW(hMod, (IntPtr)14, (m, t, n, p) => {
                if (!found && (ulong)n.ToInt64() < 0x10000) {
                    groupName = n;
                    found = true;
                }
                return false;
            }, IntPtr.Zero);
            FreeLibrary(hMod);
        }

        IntPtr hUpd = BeginUpdateResourceW(exePath, false);
        if (hUpd == IntPtr.Zero) return;

        using (var ms = new MemoryStream())
        using (var bw = new BinaryWriter(ms)) {
            bw.Write((ushort)0);
            bw.Write((ushort)1);
            bw.Write((ushort)count);
            for (int i = 0; i < count; i++) {
                int off = 6 + i * 16;
                uint size = BitConverter.ToUInt32(ico, off + 8);
                uint imgOff = BitConverter.ToUInt32(ico, off + 12);
                byte[] frame = new byte[size];
                Buffer.BlockCopy(ico, (int)imgOff, frame, 0, (int)size);
                ushort iconId = (ushort)(i + 1);
                UpdateResourceW(hUpd, (IntPtr)3, (IntPtr)iconId, 0x0409, frame, size);
                bw.Write(ico, off, 12);
                bw.Write(iconId);
            }
            bw.Flush();
            byte[] grp = ms.ToArray();
            UpdateResourceW(hUpd, (IntPtr)14, groupName, 0x0409, grp, (uint)grp.Length);
        }
        EndUpdateResourceW(hUpd, false);
    }
}
"@
    [PeIconUpdater]::SetExeIcon($velaExe, $icoSrc)
}

Write-Host "Sandboxed bundle ready: $velaExe"
