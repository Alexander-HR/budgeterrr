![budgeterrr banner logo](logos/budgeterrr-icons-parchment/budgeterrr-banner-parchment.png)

Budgeterrr is a yourrr program for knowing how your budget is going at a glance.

# Installing
Download the archive for your system from the
[latest release](https://github.com/Alexander-HR/budgeterrr/releases/latest),
unpack it and run `budgeterrr` (`budgeterrr.exe` on Windows). On macOS it is a
plain program rather than an app bundle, so double-clicking it opens Terminal
alongside the window. There are plans to
support the package managers winget, homebrew and apt as well (see issue #36).

| System                | Archive                                       |
| --------------------- | --------------------------------------------- |
| macOS (Apple Silicon) | `budgeterrr-<version>-aarch64-apple-darwin.tar.gz` |
| macOS (Intel)         | `budgeterrr-<version>-x86_64-apple-darwin.tar.gz`  |
| Windows               | `budgeterrr-<version>-x86_64-pc-windows-msvc.zip`  |
| Linux                 | `budgeterrr-<version>-x86_64-unknown-linux-gnu.tar.gz` |

## First launch: the unsigned-app warning
The release builds are not code-signed yet, so your system warns you the
first time you open Budgeterrr. This is expected.

**macOS.** macOS blocks the app with "Apple could not verify budgeterrr is free
of malware". Either:
- open **System Settings → Privacy & Security**, scroll down to the message
  about budgeterrr and click **Open Anyway**, then confirm; or
- remove the quarantine flag in Terminal, from the unpacked folder:
  `xattr -d com.apple.quarantine budgeterrr`

**Windows.** SmartScreen shows "Windows protected your PC". Click
**More info**, then **Run anyway**. The app also needs the Microsoft Edge
WebView2 runtime, which Windows 11 and up-to-date Windows 10 already have.

**Linux.** There is no warning, but the app needs the system webview. On
Debian 12+ or Ubuntu 22.04+: `sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libxdo3`.
If the file is not executable, run `chmod +x budgeterrr`.

## Building from source
Install rust-lang, download all the files and run `cargo build --release`.
The program is then in `target/release/`.

## Publishing a release
Push a version tag, for example `git tag v0.1.0 && git push origin v0.1.0`. The
[Release workflow](.github/workflows/release.yml) builds every system above and
attaches the archives to a GitHub Release for that tag. Running the workflow by
hand from the Actions tab only builds, as a dry run.

# Transactions

Create an Account to add Manual Transactions. Each Transaction has a calendar
date, a signed amount in whole krónur, and text; Transactions can be edited or
deleted and are listed newest first, one page at a time. Amounts are displayed
with periods as thousands separators, for example `1.234.567 kr.`.

# Feedback and contributions
Ay we welcome any feedback in the form of issues (https://github.com/Alexander-HR/budgeterrr/issues), but ask that before posting a new issue you search some keywords to check if your issue already exists and then you can upvote that issue instead.

If you can implement solutions to existing issues then please fork the repo, implement the solution on branch dedicated to that issue and then file a pull request (PR). It is most appreciated and probably doubles the dobloon protection possibilities of fellow budgeteerrrs.

# For developers
To open the docs, run `cargo doc --open`
