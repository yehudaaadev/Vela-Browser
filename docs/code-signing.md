# Code Signing Guide (Windows)

Oxyn release builds and installers work unsigned out of the box. When a code-signing certificate (EV/OV Authenticode or Azure Trusted Signing) is obtained, sign all executables and the installer before publishing.

## Files to Sign

1. `target\release\bundle\bootstrap.exe`
2. `target\release\bundle\oxyn_app.dll`
3. `target\release\bundle\oxyn-app.exe`
4. `target\release\oxyn-mcp-stdio.exe`
5. `target\release\OxynSetup-<version>-win64.exe` (after Inno Setup builds it)

## Signing Command (`signtool.exe`)

```powershell
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /a `
  target\release\bundle\bootstrap.exe `
  target\release\bundle\oxyn_app.dll `
  target\release\bundle\oxyn-app.exe `
  target\release\oxyn-mcp-stdio.exe
```

After running Inno Setup (`iscc`), sign the resulting installer executable and regenerate `SHA256SUMS.txt`.

## Verification

```powershell
Get-AuthenticodeSignature target\release\OxynSetup-*.exe | Format-List Status, SignerCertificate
```
