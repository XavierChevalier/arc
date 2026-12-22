# Packaging

    cargo xtask bundle --release

builds the program and writes the packages for the system it runs on in `dist`. It ends by starting
the packaged program, in an empty environment, to have it say its version: a library that is missing
is found there and not by users. Without `--release` the steps are the same with a program that is
quicker to build and slower to run.

| Option or variable | Effect |
|---|---|
| `--output <dir>` | Writes there instead of `dist`. |
| `CEF_PATH` | An unpacked Chromium, or the place to download one to. |
| `SOURCE_DATE_EPOCH` | Date of every file, in seconds since 1970, to make the same archive twice. |
| `SOLSTICE_MAINTAINER` | `Name <address>` of whoever publishes the Debian package. |
| `SOLSTICE_SIGNING_IDENTITY` | Name of a Developer ID in the keychain (macOS). |
| `SOLSTICE_NOTARY_PROFILE` | Credentials saved with `xcrun notarytool store-credentials` (macOS). |

`cargo xtask icons` draws the icon in every size from `assets/brand/app-icon.svg`, and
`cargo xtask licences` gathers the licences of the libraries. The packages contain both; neither is
kept in the repository.

The code is in `xtask`. A package is first a `Tree`, a list of paths and contents that tests can
read, and is only then written. The files that systems read (desktop entry, property lists,
description of the Debian package) are templates in `packaging`.

## Chromium

The crate `cef-dll-sys` downloads the "minimal" distribution from `cef-builds.spotifycdn.com` when
`CEF_PATH` does not hold it, into `$CEF_PATH/<version>`. It compares the archive with the SHA-1 found
in the index of the same site: this detects a damaged download, not a compromised site. The checksum
is then written in `archive.json`. When it is empty the files come from elsewhere (a distribution, a
copy), and `bundle` warns: such files may only work on the machine they are on.

The libraries come with the names of all their functions. `strip` takes them out of the packages,
which saves nearly 190 MB.

## Linux

One installation, wrapped four times:

    bin/solstice                     link to the program
    lib/solstice/                    the program, Chromium, its resources and its languages
    share/applications, icons, metainfo
    share/doc/solstice/              licences

- `solstice-<version>-linux-<arch>/`, which runs from anywhere;
- the same as `.tar.gz`. To install it for one user, without any rights:
  `tar -xzf solstice-*.tar.gz -C ~/.local --strip-components=1`;
- `solstice_<version>_<arch>.deb`, which installs it in `/usr`;
- `Solstice.AppDir`, from which `appimagetool dist/Solstice.AppDir` makes an AppImage. The tool is
  not run here, since it comes as a program to download.

The program finds Chromium through `$ORIGIN` in its search path. It runs on the version of the C
library it was built with and on later ones: `bundle` reads that version in the program and puts it
in the dependencies of the Debian package. Releases are built on Ubuntu 22.04 for that reason.

### The sandbox

Chromium isolates sites in namespaces that any user can normally create. Some systems forbid it,
Ubuntu since 23.10 with AppArmor. Chromium then needs `chrome-sandbox`, a small program that belongs
to root, runs with its rights (mode 4755) and does nothing but create these namespaces. When neither
is possible Chromium refuses to start and says so. We never turn the sandbox off by ourselves;
`--no-sandbox` exists for containers.

- **Debian package**: `chrome-sandbox` is installed with the right mode. Nothing to do.
- **Archive**: nobody can give a file to root while unpacking. Where namespaces are forbidden:

      sudo chown root:root ~/.local/lib/solstice/chrome-sandbox
      sudo chmod 4755 ~/.local/lib/solstice/chrome-sandbox

- **AppImage**: its content is mounted in a way that ignores mode 4755. Where namespaces are
  forbidden, an AppArmor profile has to allow them for the image, in `/etc/apparmor.d/solstice`:

      abi <abi/4.0>,
      include <tunables/global>
      profile solstice /path/to/Solstice*.AppImage flags=(unconfined) {
        userns,
      }

  then `sudo apparmor_parser -r /etc/apparmor.d/solstice`.

### Trying a package

`cargo xtask bundle` ends by asking the program its version, which starts nothing.
`packaging/linux/try.sh solstice` opens a page on a display in memory, waits until its colour is
there, checks that sites are in the sandbox and asks the browser to leave. It takes any program:
the one of an installed package, or `dist/solstice-<version>-linux-<arch>/bin/solstice`. The tests
of every change and the build of each release install the Debian package and run it. It needs `Xvfb`,
and an ordinary user: Chromium has no sandbox for root.

## macOS

    macos/Solstice.app
      Contents/MacOS/Solstice
      Contents/Frameworks/Chromium Embedded Framework.framework
      Contents/Frameworks/Solstice Helper*.app      five of them
      Contents/Resources                            icon, French and English, licences
    Solstice-<version>-macos-<arch>.dmg

Chromium starts its other processes from the helpers, whose names it builds itself. They hold
`solstice-helper`, which enters the sandbox and then loads the framework. The oldest system is
macOS 13, as for Chromium itself.

Without an identity everything is signed ad hoc. The application then runs on the machine that made
it; elsewhere macOS blocks it until the user allows it in System Settings, Privacy & Security. With
`SOLSTICE_SIGNING_IDENTITY` it gets the hardened runtime and a timestamp, and with
`SOLSTICE_NOTARY_PROFILE` the disk image is also sent to Apple and stapled.

Rights are as few as possible: the browser may ask for the camera, the microphone, Bluetooth and the
location; the renderer and the GPU process may compile code; nothing else.

On macOS Chromium only starts from an application: use `cargo xtask bundle` and open
`dist/macos/Solstice.app` rather than `cargo run`. For the same reason the checks of
`crates/engine/tests/browser` and `apps/solstice/tests/end_to_end` say that they are skipped there.
`packaging/macos/try.sh dist/macos/Solstice.app` starts the application, waits until a page is drawn
and asks it to leave; the tests of every change run it.

## Releases

1. Change `version` in `Cargo.toml` and merge.
2. Push the tag `v<version>`. `.github/workflows/release.yml` checks that they agree, builds the
   packages and attaches them, with their checksums, to a draft.
3. Try the packages, write the notes, publish the draft.

The workflow can also be started by hand; the packages then stay with the run. It signs for macOS
when these secrets exist: `MACOS_CERTIFICATE` (a `.p12` in base64), `MACOS_CERTIFICATE_PASSWORD`,
`MACOS_SIGNING_IDENTITY`, and for the notary `MACOS_NOTARY_APPLE_ID`, `MACOS_NOTARY_TEAM_ID` and
`MACOS_NOTARY_PASSWORD`.

Before the first release, settle what cannot change afterwards or what is missing: the identifier
`io.github.xavierchevalier.solstice` in `xtask/src/product.rs`, to which macOS ties the permissions
given by users; the licence of the project, to add to `packaging/linux/metainfo.xml` and
`packaging/linux/copyright`; and an address for the maintainer.
