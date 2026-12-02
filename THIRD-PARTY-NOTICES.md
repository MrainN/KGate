# Third-party notices

KGate's own source code is licensed under the MIT licence (see `LICENSE`). The release executable (`KGate.exe`) also contains the third-party components below. Their full licence texts are in `motor/licenses/` in this repository; the same files are packed into the executable and shown in the app under *Ayarlar > Teknik ayrıntılar > Hakkında ve lisanslar*.

## Engine (bundled unmodified)

The files in `motor/` are the official `x86_64` binaries of the GoodbyeDPI `0.2.3rc3` release. They are not built from this repository and were not modified (SHA-256 matched the official release files when they were added).

| Component | Files | Author | Licence | Upstream |
|---|---|---|---|---|
| GoodbyeDPI v0.2.3rc3 | `motor/goodbyedpi.exe` | ValdikSS | Apache License 2.0 (`LICENSE-goodbyedpi.txt`) | https://github.com/ValdikSS/GoodbyeDPI |
| WinDivert 2.2 (driver file version 2.2, as read from `WinDivert64.sys` version info; product name "WinDivert 2.2 driver") | `motor/WinDivert.dll`, `motor/WinDivert64.sys` | basil00 | GNU LGPL v3 (`LICENSE-windivert.txt`, which also contains the GNU GPL v3 text that the LGPL v3 incorporates) | https://github.com/basil00/WinDivert |
| uthash (inside GoodbyeDPI) | — | Troy D. Hanson | BSD-style (`LICENSE-uthash.txt`) | http://troydhanson.github.com/uthash/ (as given in the licence file) |
| getline (inside GoodbyeDPI) | — | The NetBSD Foundation | BSD 2-Clause (`LICENSE-getline.txt`) | — |

`WinDivert64.sys` carries a valid signature (Cloudveil Technology Inc.); `goodbyedpi.exe` and `WinDivert.dll` are unsigned.

### Corresponding source for the LGPL components

- **WinDivert:** the complete source code is published by its author at https://github.com/basil00/WinDivert (releases and tags for the 2.2 series). KGate uses the unmodified binaries that ship with GoodbyeDPI 0.2.3rc3, whose source is at https://github.com/ValdikSS/GoodbyeDPI (tag `0.2.3rc3`). KGate does not modify or statically link WinDivert; `goodbyedpi.exe` loads `WinDivert.dll` at run time from the extracted engine folder.
- **pystray** (see below): source at https://github.com/moses-palmer/pystray; the release executable contains version 0.19.5 unmodified.

If an upstream location is unavailable, the corresponding source can be requested through this repository's issues.

## Interface libraries (packed into the executable by PyInstaller)

| Component | Version in 1.0.0 build | Licence | Licence file |
|---|---|---|---|
| pywebview | 6.2.1 | BSD 3-Clause | `LICENSE-pywebview.txt` |
| Microsoft WebView2 SDK (Core/WinForms/Loader DLLs shipped with pywebview) | as shipped with pywebview 6.2.1 | BSD 3-Clause-style (Microsoft) | `LICENSE-webview2.txt` |
| pystray | 0.19.5 | GNU LGPL v3 | `LICENSE-pystray.txt` |
| Pillow | 13.0.0 | MIT-CMU | `LICENSE-pillow.txt` |
| Python.NET (pythonnet) | 3.2.1 | MIT | `LICENSE-pythonnet.txt` |
| clr-loader | 0.3.1 | MIT | `LICENSE-clr-loader.txt` |
| Bottle | 0.13.4 | MIT | `LICENSE-bottle.txt` |
| proxy_tools | 0.1.0 | MIT | `LICENSE-proxy-tools.txt` |
| typing_extensions | 4.16.0 | PSF License | `LICENSE-typing-extensions.txt` |
| six | 1.17.0 | MIT | `LICENSE-six.txt` |
| cffi | 2.1.1 | MIT-0 | `LICENSE-cffi.txt` |
| pycparser | 3.12 | BSD 3-Clause | `LICENSE-pycparser.txt` |
| packaging | 26.3 | Apache 2.0 or BSD 2-Clause | `LICENSE-packaging.txt` |
| setuptools (only its small `_distutils_hack` module) | 84.2.1 | MIT | `LICENSE-setuptools.txt` |
| Python | 3.13.16 | PSF License | `LICENSE-python.txt` |

The window itself is drawn by **Microsoft Edge WebView2 Runtime**, which is part of Windows 10/11 and is not included in KGate.

### Also inside the executable (runtime)

These are pulled in by the Python runtime and PyInstaller. Since 1.2.3 the OpenSSL, libffi and PyInstaller texts are in `motor/licenses/` (`LICENSE-openssl.txt`, `LICENSE-libffi.txt`, `LICENSE-pyinstaller.txt`). The Visual C++ runtime is redistributed under Microsoft's redistributable terms, which do not require shipping a licence text.

| Component | Licence | Upstream |
|---|---|---|
| OpenSSL 3.5 (`libssl-3-x64.dll`, `libcrypto-3-x64.dll`) | Apache License 2.0 (`LICENSE-openssl.txt`) | https://www.openssl.org/ |
| libffi (`libffi-8.dll`) | MIT | https://github.com/libffi/libffi |
| PyInstaller bootloader | GNU GPL v2 with the bootloader exception (allows distributing programs built with it under any licence) | https://github.com/pyinstaller/pyinstaller |
| Microsoft Visual C++ runtime (`VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`) | Microsoft redistributable licence | https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist |

## Settings data

The preset profiles (Ayar 1–4, DNS ports) are adapted from community-shared open-source GoodbyeDPI configurations. The sources of the built-in domain lists are linked in `katalog.json` (`kaynak` field).

KGate is not affiliated with or endorsed by the authors of these projects, or by the owners of the apps and services in the built-in lists, Google or Microsoft.
