# Contributing to Madify

Thanks for wanting to help. Bug fixes, features, translations, and documentation are all welcome. Madify is licensed under the [MIT license](LICENSE), and by contributing you agree your work is licensed the same way.

## Before you start

For anything larger than a small fix, open an [issue](https://github.com/madriztra/Madify/issues) first so we can agree on the approach before you spend time on it.

## Making a change

1. Fork this repository and create a branch for your change.
2. Build and test on 64-bit Windows with the MSVC Rust toolchain:
   ```powershell
   .\build.ps1 -Test
   ```
   The tests must pass. See the [README](README.md#build) for build details and the project layout.
3. Keep the change focused, and match the style of the surrounding code.
4. Open a pull request that says what changed and why.

## Translations

Interface text lives in `assets/lang.txt`, one line per string as `id|en|es|zh` (Indonesian, English, Spanish, Chinese). Keep the number of `{}` placeholders the same across all four columns — the tests check this.

## End-to-end tests
Madify can drive itself, which is how a change gets tested for real. Start the browser with `--ipc`, then send it commands with `--cli`; see [CLI control](README.md#cli-control-automation) for the full list. A regression test is a JSON script run with:
```powershell
.\target\debug\madify.exe --cli script <file.json>
```
Each step acts on the window and asserts one field of the reply, so a failing run names the step that broke. Prefer this over a unit test when the bug only shows up in the real window: layout, focus, navigation, fullscreen.

## Security

Please do not open a public issue for a security problem. Use [private vulnerability reporting](https://github.com/madriztra/Madify/security/advisories/new) instead.
