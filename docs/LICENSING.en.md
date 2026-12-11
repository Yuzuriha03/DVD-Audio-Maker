# Licensing and legal notes

[简体中文](LICENSING.md) | [English](LICENSING.en.md) | [日本語](LICENSING.ja.md)

> This document includes architecture and distribution notes from earlier project stages. For the current repository and release contents, see the [project README](../README.en.md) and [third-party notices](../tools/win-build/docs/THIRD-PARTY.en.txt). Historical workflow descriptions do not describe current runtime dependencies.

This document records the repository's licensing, attribution of third-party components and legal considerations for MLP encoding.

---

## 1. Repository license: GPL-3.0

**The repository is distributed under [GPL-3.0](https://www.gnu.org/licenses/gpl-3.0.html).** See the root `LICENSE` for the full text.

### Why GPL-3.0 is used

The project's author and LPCM packing rules were translated from modified
[dvda-author](https://github.com/fabnicol/dvda-author) code into Rust. Upstream
attribution and GPL licensing are retained. The current repository includes:

- `rust/crates/dvda-author`: the Rust author, IFO/AOB generation and ISO writer
- `rust/crates/dvda-author/tests/fixtures/legacy-source-provenance.json`: retired
  source revisions, hashes, copyright notices and golden fixture provenance

The implementation scope, acceptance records and historical change notes
(`RUST-AUTHOR-MIGRATION.md`, `DVDA-AUTHOR-CHANGES.md`, `DVDA-AUTHOR-DISABLED.md`)
are kept only in the local source working copy and are not published with the
repository.

The old C mirror and `docs/dvda-author-changes.patch` have been removed. Both can
be recovered from this repository at commit
`6c5086127590001c544373783653fe991f0ebaeb`. Source cleanup does not change licensing
or attribution requirements.

The upstream dvda-author licensing record is:

| Item | Value |
|------|-----|
| Repository `COPYING` | **GNU GPL version 3** (June 29, 2007) |
| Most source-file headers | "GNU General Public License ... either **version 2** of the License, or (at your option) any later version" |
| In-program license statement | "either **version 3** of the License, or (at your option) any later version" |

The source headers say "v2 or later", permitting use under GPL-3.0.
The project also distributes GPL-3.0 in `COPYING`, so this repository uses **GPL-3.0**.

### This repository's own programs

The current GUI, CLI, author, media and image adapters, and MLP encoder are
implemented in Rust. The repository uniformly adopts GPL-3.0. The old C# and
Python entry points remain in Git history. Current packages use in-process Rust
implementations and required third-party libraries; see the third-party notices.

---

## 2. Third-party attribution

### dvda-author

```
Copyright Dave Chapman 2005
Copyright Fabrice Nicol 2007-2019
Copyright Lee and Tim Feldkamp 2008-2009
License: GPL-3.0
```

Copyright in the upstream code belongs to its original authors. The Rust port
retains corresponding attribution, golden fixtures and source provenance records.

### FFmpeg

The early workflow described in this review used system FFmpeg (tested with 8.0.1) for decoding and MLP encoding. Current official static builds compile FFmpeg 9.0.2 with `--enable-gpl --enable-version3 --enable-libsoxr` (while the project's own Rust encoder produces MLP), so the FFmpeg build is **GPL-3.0-or-later** and statically linked `libsoxr 0.1.3` is **LGPL-2.1-or-later**:

| Build or component | License |
|------|------|
| Current official static FFmpeg 9.0.2 (`--enable-gpl --enable-version3`) | **GPL-3.0-or-later** |
| **libsoxr 0.1.3** (statically linked) | **LGPL-2.1-or-later** |
| Default FFmpeg build / **MLP codecs** (`mlpdec.c` / `mlpenc.c`, without GPL options) | **LGPL-2.1-or-later** |

Linking compatibility:

- DVD-Audio Maker (**GPL-3.0**) + FFmpeg 9.0.2 (**GPL-3.0-or-later**) + `libsoxr 0.1.3` (**LGPL-2.1-or-later**) are mutually compatible (see `FFMPEG-LICENSE.txt` for the separate notice and full LGPL-2.1 text).
- To build a stripped-down LGPL-only variant from source, remove `--enable-gpl`, `--enable-version3`, and `--enable-nonfree` and update packaging notices accordingly.

---

## 3. Legal considerations for MLP encoding

**Review this point carefully.**

MLP (Meridian Lossless Packing) is technology owned by **Dolby**. FFmpeg marks its MLP encoder
as **experimental**, which is why its historical encoding command requires `-strict -2`:

```bash
ffmpeg -i input.flac -c:a mlp -strict -2 output.mlp
#                          ^^^^^^^^^^^^ Without this, it reports "Experimental feature"
```

dvda-author's own help text also states:

> `--encode` Use this option to encode to MLP audio.
> This option is based on the ffmpeg encoder and **subject to the same legal
> restrictions as those applying to the MLP ffmpeg encoder**.

The historical toolchain did not use dvda-author's `--encode`: it pre-encoded MLP with the FFmpeg CLI,
then passed MLP to dvda-author for packaging. That used the same encoder, so the same warning applied to that historical workflow.

**Practical notes:**

- Check the rules applicable to MLP encoding in your jurisdiction.
- Keep your sources unchanged, as this workflow does. Consider an LPCM workflow when appropriate.
- This repository supplies a technical implementation, not a guarantee of legal compliance.

---

## 4. Audio content

**The repository contains no audio, music or artwork files.**

Users supply their own source content and must have the necessary rights to use it.
The toolchain contains no decryption or copyright-protection bypass. If an input is damaged,
such as an incomplete protected download, decoding checks report the problem and stop rather than attempting to bypass protection.

---

## 5. Disclaimer

This software is distributed under GPL-3.0 **without warranty**. The author is not responsible for consequences
of using it, including disc-authoring failure, data loss or legal disputes.
