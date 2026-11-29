# winget (stage 2)

Windows releases are disabled until the app has been tested on Windows. To enable them:

1. Test the MSI from a `workflow_dispatch` run of `release.yml` (with `ENABLE_WINDOWS_RELEASE=true`, the
   `windows-installers` artifact holds the `.msi` and NSIS `.exe`).
2. Publish a release that includes the MSI (set the repository variable `ENABLE_WINDOWS_RELEASE` to `true`
   before tagging).
3. **First submission is manual.** `winget-releaser` can only update a package that already exists in
   [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs):

   ```powershell
   winget install Microsoft.WingetCreate
   wingetcreate new https://github.com/thom-ek/lokilog/releases/download/vX.Y.Z/LokiLog_X.Y.Z_x64_en-US.msi
   ```

   Use `ThomEk.LokiLog` as the package identifier (it must match `identifier` in `release.yml`),
   publisher "Tomasz Muszyński", license MIT, and submit the PR (`wingetcreate` can open it for you).
4. Fork `microsoft/winget-pkgs` to your account and create a classic PAT with the `public_repo` scope.
   Store it as the `WINGET_TOKEN` secret in the `release` environment.

From then on every stable tag opens a winget-pkgs PR automatically.

Notes:

- Use the MSI for winget (silent install/upgrade works out of the box; `installers-regex: '\.msi$'`).
- Unsigned installers are accepted by winget, but SmartScreen warns on first run. Signing (e.g. Azure
  Trusted Signing via `bundle.windows.signCommand`) is planned together with the Microsoft Store release.
