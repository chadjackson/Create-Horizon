# Notices

## Create

This mod is a Rust rewrite of [Create](https://github.com/Creators-of-Create/Create) for Horizon, by
saint (leanwrldd on GitHub). It is not made or endorsed by the Create Team.

Create is by the Create Team / the Creators of Create. Its licence is in two parts:

- **Code: MIT.** Create's gameplay rules are ported from its MIT-licensed source. This mod's code is MIT as well,
  under `LICENSE` beside this file, which keeps Create's copyright line.
- **Assets: All Rights Reserved.** Create's own assets are the files under `src/main/resources/assets/` in Create's
  repository: models, textures, sounds and language text. This package doesn't carry them. The
  launcher layers them from the player's own copy of Create's jar (`create-1.21.1-6.0.10.jar`, fetched from
  Modrinth by its exact hash), as `[[jar]]` in `horizon-mod.toml` asks.
- **What the package still has under `assets/create/`** is only what the port must change for Horizon, and none of
  Create's text: the content build drops every file the jar has unchanged and every language entry whose text is the
  jar's (`tools/build_content.py`, `prune_jar_copies`). Create's words (names, the goggles' overlay, Ponder's titles and
  captions) are read from the jar's language file by key at run time.
  - 104 block states the port refits (fewer state properties than Create's, for Horizon's block declarations). They are
    made from files under `src/generated/resources/` in Create's repository, which its `LICENSE.md` puts under the MIT
    licence. The block states of the carriage anchor and the crafting blueprint are the port's own.
  - The item definitions are the port's own; each one only names Create's model.
  - The Water Wheels' wood models name Create's model as their parent and only vanilla's wood sprites.
  - Ponder's scenes (`assets/create/ponder/`): the steps of Create's scenes (its MIT code) with language keys for the text.
    They hold none of Create's scene structures: the blocks of a scene are read from the player's Create jar at run time.

Create's data files (recipes, loot tables, tags) are under its MIT code licence.

## Ponder

Ponder's interface sheets (`assets/create/textures/gui/ponder/logo.png` and `widgets.png`) come from
[Ponder](https://github.com/Creators-of-Create/Ponder) 1.0.82, which is under the MIT licence:

Copyright (c) 2022 The Create Team

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Libraries

- [Horizon](https://gitlab.com/horizon-rust/horizon)'s mod SDK (`horizon-mod-api`): LGPL-3.0-or-later. It isn't in this
  package. The launcher fetches the SDK for the pinned game build and compiles the mod against it.
- [flate2](https://github.com/rust-lang/flate2-rs) 1.1.10: MIT OR Apache-2.0.
- [zlib-rs](https://github.com/trifectatechfoundation/zlib-rs) 0.6.8: Zlib.
- [crc32fast](https://github.com/srijs/rust-crc32fast) 1.5.2: MIT OR Apache-2.0.
- [cfg-if](https://github.com/rust-lang/cfg-if) 1.0.5: MIT OR Apache-2.0.

Minecraft is a trademark of Mojang Synergies AB. This mod contains no Minecraft, Mojang or Microsoft code or assets.
Horizon players use their own copy of the game.

## Oracle (not shipped)

`oracle/` holds the parity harness for Create 6.0.10: `run.py`, a NeoForge probe under `oracle/probe`, its checked
results under `oracle/results`, and the scenarios. It is a development tool and is not in the package. The Create JAR
is downloaded outside the repository and is never committed. `inventory.json`, `stress.tsv` and `scenarios.tsv` are
numbers and ids observed from Create; they contain no Create assets.

## Airships (the airship stage: Simulated and Aeronautics)

The blocks `simulated:*`, `aeronautics:*` and `offroad:*` port the behaviour of **Create Simulated**, **Create Aeronautics**
and **Offroad** (the three parts of the Create Aeronautics bundle)
(the Simulated Team / The Creators of Aeronautics, https://github.com/Creators-of-Aeronautics/Simulated-Project),
whose code is MIT and whose art is All Rights Reserved. No code of theirs was read or copied: the port works from their
public pages, their in-game texts and data, and measurements of the running game. Their art is not in this package; a
player can layer it from their own copy of the jar (`tools/aeronautics_art.py`).

The recipes and tags under `data/simulated/`, `data/aeronautics/` and `data/offroad/` are theirs, from the mods' `data/` (MIT License,
Copyright (c) The Simulated Team / The Creators of Aeronautics), converted to 26.3's recipe format by `tools/content_aeronautics_data.py`.

The block property table `src/kinetics/src/rules/airship_physics_data.rs` (`tools/airship_physics_data.py`) is data:
the mods' own `physics_block_properties` and `floating_materials` (MIT, as above), and the values of Sable's data-pack
rules and block tags (mass classes, volumes, friction, restitution, fragile, end stone floating) as the Cogtopia port's
Java oracle captured them, `tests/java-oracles/sable_block_properties.json` at https://github.com/a11q1/cogtopia-horizon
(MIT License, Copyright (c) 2026 Cogtopia Horizon contributors). Numbers only; no Sable file is copied.

Physics is not Sable's: Sable is PolyForm Shield and none of its code is used. It runs on:

- **sable-core** and **cogtopia-physics-api** (`src/vendor/`), from https://github.com/a11q1/cogtopia-horizon at
  505102e, MIT License, Copyright (c) 2026 Cogtopia Horizon contributors. Changed: explicit dependency versions, and
  sable-core uses the vendored Rapier below, wakes a body at once (`wake_body`), and lets hulls slide over the seams
  between terrain blocks (`TerrainSeams`). The MIT terms are those of this package's LICENSE, with that copyright line.
- **simulated-core** (`src/vendor/simulated-core`), from the same repository and commit, under the same licence and
  copyright line: the soft constraint solver that joins ships (the Swivel Bearing's hinge). Changed: explicit dependency
  versions, a joint's rotation can have a stiffness and damping of its own (`ConstraintSpec::with_angular`), and its JSON
  round-trip tests and `tests/` folder are left out (they need crates the package doesn't pin).
- **offroad-core** (`src/vendor/offroad-core`), from the same repository and commit, same licence and copyright: the
  wheels of Offroad (suspension, tyres, brakes and steering, with the Java lab's measured laws). Changed: explicit
  dependency versions, and its tests and their test world are left out.
- **Rapier** 0.36.1 (`src/vendor/rapier3d`, https://rapier.rs), Copyright (c) Dimforge, Apache License 2.0. Changed:
  the `profiling` dependency and its `#[profiling::function]` timing attributes are removed, and its example and tests
  are left out. The licence's text follows.

```
Apache License
                        Version 2.0, January 2004
                     https://www.apache.org/licenses/LICENSE-2.0

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

   "License" shall mean the terms and conditions for use, reproduction,
   and distribution as defined by Sections 1 through 9 of this document.

   "Licensor" shall mean the copyright owner or entity authorized by
   the copyright owner that is granting the License.

   "Legal Entity" shall mean the union of the acting entity and all
   other entities that control, are controlled by, or are under common
   control with that entity. For the purposes of this definition,
   "control" means (i) the power, direct or indirect, to cause the
   direction or management of such entity, whether by contract or
   otherwise, or (ii) ownership of fifty percent (50%) or more of the
   outstanding shares, or (iii) beneficial ownership of such entity.

   "You" (or "Your") shall mean an individual or Legal Entity
   exercising permissions granted by this License.

   "Source" form shall mean the preferred form for making modifications,
   including but not limited to software source code, documentation
   source, and configuration files.

   "Object" form shall mean any form resulting from mechanical
   transformation or translation of a Source form, including but
   not limited to compiled object code, generated documentation,
   and conversions to other media types.

   "Work" shall mean the work of authorship, whether in Source or
   Object form, made available under the License, as indicated by a
   copyright notice that is included in or attached to the work
   (an example is provided in the Appendix below).

   "Derivative Works" shall mean any work, whether in Source or Object
   form, that is based on (or derived from) the Work and for which the
   editorial revisions, annotations, elaborations, or other modifications
   represent, as a whole, an original work of authorship. For the purposes
   of this License, Derivative Works shall not include works that remain
   separable from, or merely link (or bind by name) to the interfaces of,
   the Work and Derivative Works thereof.

   "Contribution" shall mean any work of authorship, including
   the original version of the Work and any modifications or additions
   to that Work or Derivative Works thereof, that is intentionally
   submitted to Licensor for inclusion in the Work by the copyright owner
   or by an individual or Legal Entity authorized to submit on behalf of
   the copyright owner. For the purposes of this definition, "submitted"
   means any form of electronic, verbal, or written communication sent
   to the Licensor or its representatives, including but not limited to
   communication on electronic mailing lists, source code control systems,
   and issue tracking systems that are managed by, or on behalf of, the
   Licensor for the purpose of discussing and improving the Work, but
   excluding communication that is conspicuously marked or otherwise
   designated in writing by the copyright owner as "Not a Contribution."

   "Contributor" shall mean Licensor and any individual or Legal Entity
   on behalf of whom a Contribution has been received by Licensor and
   subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   copyright license to reproduce, prepare Derivative Works of,
   publicly display, publicly perform, sublicense, and distribute the
   Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   (except as stated in this section) patent license to make, have made,
   use, offer to sell, sell, import, and otherwise transfer the Work,
   where such license applies only to those patent claims licensable
   by such Contributor that are necessarily infringed by their
   Contribution(s) alone or by combination of their Contribution(s)
   with the Work to which such Contribution(s) was submitted. If You
   institute patent litigation against any entity (including a
   cross-claim or counterclaim in a lawsuit) alleging that the Work
   or a Contribution incorporated within the Work constitutes direct
   or contributory patent infringement, then any patent licenses
   granted to You under this License for that Work shall terminate
   as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the
   Work or Derivative Works thereof in any medium, with or without
   modifications, and in Source or Object form, provided that You
   meet the following conditions:

   (a) You must give any other recipients of the Work or
       Derivative Works a copy of this License; and

   (b) You must cause any modified files to carry prominent notices
       stating that You changed the files; and

   (c) You must retain, in the Source form of any Derivative Works
       that You distribute, all copyright, patent, trademark, and
       attribution notices from the Source form of the Work,
       excluding those notices that do not pertain to any part of
       the Derivative Works; and

   (d) If the Work includes a "NOTICE" text file as part of its
       distribution, then any Derivative Works that You distribute must
       include a readable copy of the attribution notices contained
       within such NOTICE file, excluding those notices that do not
       pertain to any part of the Derivative Works, in at least one
       of the following places: within a NOTICE text file distributed
       as part of the Derivative Works; within the Source form or
       documentation, if provided along with the Derivative Works; or,
       within a display generated by the Derivative Works, if and
       wherever such third-party notices normally appear. The contents
       of the NOTICE file are for informational purposes only and
       do not modify the License. You may add Your own attribution
       notices within Derivative Works that You distribute, alongside
       or as an addendum to the NOTICE text from the Work, provided
       that such additional attribution notices cannot be construed
       as modifying the License.

   You may add Your own copyright statement to Your modifications and
   may provide additional or different license terms and conditions
   for use, reproduction, or distribution of Your modifications, or
   for any such Derivative Works as a whole, provided Your use,
   reproduction, and distribution of the Work otherwise complies with
   the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise,
   any Contribution intentionally submitted for inclusion in the Work
   by You to the Licensor shall be under the terms and conditions of
   this License, without any additional terms or conditions.
   Notwithstanding the above, nothing herein shall supersede or modify
   the terms of any separate license agreement you may have executed
   with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade
   names, trademarks, service marks, or product names of the Licensor,
   except as required for reasonable and customary use in describing the
   origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or
   agreed to in writing, Licensor provides the Work (and each
   Contributor provides its Contributions) on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
   implied, including, without limitation, any warranties or conditions
   of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
   PARTICULAR PURPOSE. You are solely responsible for determining the
   appropriateness of using or redistributing the Work and assume any
   risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory,
   whether in tort (including negligence), contract, or otherwise,
   unless required by applicable law (such as deliberate and grossly
   negligent acts) or agreed to in writing, shall any Contributor be
   liable to You for damages, including any direct, indirect, special,
   incidental, or consequential damages of any character arising as a
   result of this License or out of the use or inability to use the
   Work (including but not limited to damages for loss of goodwill,
   work stoppage, computer failure or malfunction, or any and all
   other commercial damages or losses), even if such Contributor
   has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing
   the Work or Derivative Works thereof, You may choose to offer,
   and charge a fee for, acceptance of support, warranty, indemnity,
   or other liability obligations and/or rights consistent with this
   License. However, in accepting such obligations, You may act only
   on Your own behalf and on Your sole responsibility, not on behalf
   of any other Contributor, and only if You agree to indemnify,
   defend, and hold each Contributor harmless for any liability
   incurred by, or claims asserted against, such Contributor by reason
   of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS

APPENDIX: How to apply the Apache License to your work.

   To apply the Apache License to your work, attach the following
   boilerplate notice, with the fields enclosed by brackets "[]"
   replaced with your own identifying information. (Don't include
   the brackets!)  The text should be enclosed in the appropriate
   comment syntax for the file format. We also recommend that a
   file or class name and description of purpose be included on the
   same "printed page" as the copyright notice for easier
   identification within third-party archives.

Copyright [yyyy] [name of copyright owner]

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

	https://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```
