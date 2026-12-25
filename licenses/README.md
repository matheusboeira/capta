# Licenses

capta and its text reader, capta-reader, are Copyright © 2026 Matheus Boeira Dias and free software under the [GNU General Public License](https://github.com/matheusboeira/capta/blob/main/LICENSE), version 3 or later. Their source code is at https://github.com/matheusboeira/capta.

They contain the works of others below. Each keeps its own license, whose full text is in a file of this folder. The exact version of each library is in `Cargo.lock`, in the source code.

## Reading models

Inside capta-reader and in the language packs, from [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), converted to ONNX by [RapidOCR](https://github.com/RapidAI/RapidOCR).

| Model | Copyright | License |
| --- | --- | --- |
| PP-OCRv6: tiny detection and small recognition | Copyright (c) 2016 PaddlePaddle Authors. All Rights Reserved. | [Apache 2.0](Apache-2.0.md) |
| PP-OCRv5: mobile recognition of Arabic, Cyrillic, Greek, Korean and Thai | Copyright (c) 2016 PaddlePaddle Authors. All Rights Reserved. | [Apache 2.0](Apache-2.0.md) |

**Changed by capta:** the weights were turned into 16-bit numbers, and the signs of other alphabets were taken out of the main reading model and of the Chinese and Japanese one.

## Libraries of capta

| Library | Copyright | License |
| --- | --- | --- |
| tiny-skia, tiny-skia-path | Copyright (c) 2011 Google Inc. All rights reserved.<br>Copyright (c) 2020 Yevhenii Reizner All rights reserved. | [BSD 3-Clause](tiny-skia.md) |
| arrayref | Copyright (c) 2015 David Roundy | [BSD 2-Clause](arrayref.md) |
| strict-num | Copyright (c) 2022 Yevhenii Reizner | [MIT](strict-num.md) |
| windows and the other windows-* crates | Copyright (c) Microsoft Corporation. | [Apache 2.0](Apache-2.0.md) |
| arrayvec | Copyright (c) Ulrik Sverdrup "bluss" 2015-2023 | [Apache 2.0](Apache-2.0.md) |
| bytemuck | Copyright (c) 2019 Daniel "Lokathor" Gee. | [Apache 2.0](Apache-2.0.md) |
| cfg-if | Copyright (c) 2014 Alex Crichton | [Apache 2.0](Apache-2.0.md) |
| log | Copyright (c) 2014 The Rust Project Developers | [Apache 2.0](Apache-2.0.md) |

## Libraries of capta-reader

| Library | Copyright | License |
| --- | --- | --- |
| rten and the other rten-* crates | Copyright (c) 2026 RTen project contributors | [Apache 2.0](Apache-2.0.md) |
| The exponential function in rten-vecmath, based on work by Norbert Juffa | Copyright (c) 2015-2021, Norbert Juffa | [BSD 2-Clause](norbert-juffa-expf.md) |
| rayon, rayon-core | Copyright (c) 2010 The Rust Project Developers | [Apache 2.0](Apache-2.0.md) |
| crossbeam-deque, crossbeam-epoch, crossbeam-utils | Copyright (c) 2019 The Crossbeam Project Developers | [Apache 2.0](Apache-2.0.md) |
| smallvec | Copyright (c) 2018 The Servo Project Developers | [Apache 2.0](Apache-2.0.md) |
| num_cpus | Copyright (c) 2015-2025 Sean McArthur | [Apache 2.0](Apache-2.0.md) |
| either | Copyright (c) 2015 | [Apache 2.0](Apache-2.0.md) |
| rustc-hash | The Rust Project Developers | [Apache 2.0](Apache-2.0.md) |
| typeid | David Tolnay | [Apache 2.0](Apache-2.0.md) |

## Rust standard library, in both

| Part | Copyright | License |
| --- | --- | --- |
| Library | [The Rust Project Developers](https://thanks.rust-lang.org) | [Apache 2.0](Apache-2.0.md) |
| Character tables | Copyright © 1991-2024 Unicode, Inc. | [Unicode 3.0](Unicode-3.0.md) |
| Low level and math functions | The authors listed in the license | [MIT](rust-libm.md) |

The names above belong to their owners and only say where these parts come from. Their owners do not endorse capta.
