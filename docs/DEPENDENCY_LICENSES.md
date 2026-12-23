# Dependency licence inventory

Generated 2026-12-21 by `scripts/gen-licenses.py` from the resolved dependency graphs (Rust: `cargo metadata`, shipped normal/build dependencies only; frontend: `pnpm licenses list --prod`; collab-server and mcp-server: installed packages). Licence strings are as declared by each package.

- Rust crates shipped: **410**
- JavaScript packages: **200** (frontend production deps, collab-server, mcp-server)

## Items needing attention (copyleft, weak copyleft, unknown)

| Component | Package | Version | Licence | Assessment |
|---|---|---|---|---|
| backend | r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | Triple-licensed (MIT OR Apache-2.0 OR LGPL); used under MIT/Apache. |
| backend | r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | Triple-licensed (MIT OR Apache-2.0 OR LGPL); used under MIT/Apache. |
| frontend | @img/sharp-libvips-linux-arm64 | 1.3.5 | LGPL-3.0-or-later | LGPL binary loaded dynamically by sharp (Next.js image optimisation); dynamic linking is compatible with proprietary use — keep the notice. Removable with images.unoptimized. |
| frontend | jszip | 3.10.2 | (MIT OR GPL-3.0-or-later) | Dual/multi-licensed; used under the permissive option. |

No AGPL, SSPL or BUSL licensed code is included.

## Licence totals

| Licence | Rust crates |
|---|---|
| MIT OR Apache-2.0 | 206 |
| MIT | 65 |
| Apache-2.0 OR MIT | 50 |
| Unicode-3.0 | 18 |
| MIT/Apache-2.0 | 17 |
| BSD-3-Clause | 6 |
| Apache-2.0 | 5 |
| Unlicense OR MIT | 3 |
| ISC | 3 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 3 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 3 |
| Apache-2.0/MIT | 2 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 2 |
| Unlicense/MIT | 2 |
| Zlib | 2 |
| Apache-2.0 OR ISC OR MIT | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| Apache-2.0 OR BSL-1.0 OR MIT | 2 |
| CDLA-Permissive-2.0 | 2 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| BSD-3-Clause/MIT | 1 |
| (Apache-2.0 OR MIT) AND BSD-3-Clause | 1 |
| MIT OR Apache-2.0 OR BSD-1-Clause | 1 |
| Apache-2.0 / MIT | 1 |
| MIT OR Apache-2.0 OR Zlib | 1 |
| MIT AND BSD-3-Clause | 1 |
| 0BSD | 1 |
| Apache-2.0 AND ISC | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| Zlib OR Apache-2.0 OR MIT | 1 |

| Licence | JS packages |
|---|---|
| MIT | 168 |
| ISC | 12 |
| Apache-2.0 | 6 |
| BSD-3-Clause | 4 |
| BSD-2-Clause | 4 |
| 0BSD | 1 |
| LGPL-3.0-or-later | 1 |
| CC-BY-4.0 | 1 |
| BSD | 1 |
| (MIT OR GPL-3.0-or-later) | 1 |
| (MIT AND Zlib) | 1 |

## Full list — Rust

| Crate | Version | Licence |
|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| aead | 0.5.2 | MIT OR Apache-2.0 |
| aes | 0.8.4 | MIT OR Apache-2.0 |
| aes | 0.9.4 | MIT OR Apache-2.0 |
| aes-gcm | 0.10.3 | Apache-2.0 OR MIT |
| aho-corasick | 1.1.5 | Unlicense OR MIT |
| alloc-no-stdlib | 2.0.4 | BSD-3-Clause |
| alloc-stdlib | 0.2.4 | BSD-3-Clause |
| allocator-api2 | 0.2.22 | MIT OR Apache-2.0 |
| android_system_properties | 0.1.7 | MIT OR Apache-2.0 |
| anyhow | 1.0.105 | MIT OR Apache-2.0 |
| argon2 | 0.5.3 | MIT OR Apache-2.0 |
| arrayvec | 0.7.9 | MIT OR Apache-2.0 |
| async-trait | 0.1.92 | MIT OR Apache-2.0 |
| atoi | 2.0.0 | MIT |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT |
| autocfg | 1.5.1 | Apache-2.0 OR MIT |
| axum | 0.8.9 | MIT |
| axum-core | 0.5.6 | MIT |
| axum-macros | 0.5.1 | MIT |
| base16ct | 1.0.0 | Apache-2.0 OR MIT |
| base32 | 0.5.1 | MIT OR Apache-2.0 |
| base64 | 0.22.1 | MIT OR Apache-2.0 |
| base64 | 0.23.1 | MIT OR Apache-2.0 |
| base64ct | 1.8.3 | Apache-2.0 OR MIT |
| bindgen | 0.72.1 | BSD-3-Clause |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| blake2 | 0.10.6 | MIT OR Apache-2.0 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| block-buffer | 0.12.1 | MIT OR Apache-2.0 |
| block-padding | 0.4.2 | MIT OR Apache-2.0 |
| borsh | 1.8.1 | MIT OR Apache-2.0 |
| borsh-derive | 1.8.1 | Apache-2.0 |
| brotli-decompressor | 5.0.3 | BSD-3-Clause/MIT |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 |
| byteorder | 1.5.1 | Unlicense OR MIT |
| bytes | 1.12.2 | MIT |
| cbc | 0.2.1 | MIT OR Apache-2.0 |
| cc | 1.12.0 | MIT OR Apache-2.0 |
| cexpr | 0.6.0 | Apache-2.0/MIT |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| cfg_aliases | 0.2.2 | MIT |
| chacha20 | 0.10.2 | MIT OR Apache-2.0 |
| chrono | 0.4.45 | MIT OR Apache-2.0 |
| cipher | 0.4.4 | MIT OR Apache-2.0 |
| cipher | 0.5.2 | MIT OR Apache-2.0 |
| clang-sys | 1.9.1 | Apache-2.0 |
| cmov | 0.5.4 | Apache-2.0 OR MIT |
| const-oid | 0.10.3 | Apache-2.0 OR MIT |
| const-oid | 0.9.6 | Apache-2.0 OR MIT |
| constant_time_eq | 0.3.1 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| constant_time_eq | 0.6.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| core-foundation-sys | 0.8.7 | MIT OR Apache-2.0 |
| core_detect | 1.0.0 | MIT/Apache-2.0 |
| cpubits | 0.1.1 | MIT OR Apache-2.0 |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 |
| crc | 3.4.0 | MIT OR Apache-2.0 |
| crc-catalog | 2.5.0 | MIT OR Apache-2.0 |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 |
| crossbeam-queue | 0.3.14 | MIT OR Apache-2.0 |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 |
| crypto-bigint | 0.7.12 | Apache-2.0 OR MIT |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 |
| crypto-primes | 0.7.2 | Apache-2.0 OR MIT |
| csv | 1.4.0 | Unlicense/MIT |
| csv-core | 0.1.13 | Unlicense/MIT |
| ctr | 0.9.2 | MIT OR Apache-2.0 |
| ctutils | 0.4.9 | Apache-2.0 OR MIT |
| curve25519-dalek | 5.1.0 | BSD-3-Clause |
| curve25519-dalek-derive | 0.1.1 | MIT/Apache-2.0 |
| darling | 0.20.11 | MIT |
| darling_core | 0.20.11 | MIT |
| darling_macro | 0.20.11 | MIT |
| data-encoding | 2.11.1 | MIT |
| der | 0.7.10 | Apache-2.0 OR MIT |
| der | 0.8.3 | Apache-2.0 OR MIT |
| derive_builder | 0.20.2 | MIT OR Apache-2.0 |
| derive_builder_core | 0.20.2 | MIT OR Apache-2.0 |
| derive_builder_macro | 0.20.2 | MIT OR Apache-2.0 |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| digest | 0.11.3 | MIT OR Apache-2.0 |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 |
| dotenvy | 0.15.7 | MIT |
| ecb | 0.2.1 | MIT OR Apache-2.0 |
| ecdsa | 0.17.0 | Apache-2.0 OR MIT |
| ed25519 | 3.0.0 | Apache-2.0 OR MIT |
| ed25519-dalek | 3.0.0 | BSD-3-Clause |
| either | 1.19.0 | MIT OR Apache-2.0 |
| elliptic-curve | 0.14.3 | Apache-2.0 OR MIT |
| email-encoding | 0.4.4 | MIT OR Apache-2.0 |
| email_address | 0.2.10 | MIT OR Apache-2.0 |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| errno | 0.3.15 | MIT OR Apache-2.0 |
| etcetera | 0.8.0 | MIT OR Apache-2.0 |
| event-listener | 5.4.2 | Apache-2.0 OR MIT |
| fastrand | 2.5.0 | Apache-2.0 OR MIT |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| ff | 0.14.0 | MIT/Apache-2.0 |
| fiat-crypto | 0.3.0 | MIT OR Apache-2.0 OR BSD-1-Clause |
| find-msvc-tools | 0.1.16 | MIT OR Apache-2.0 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| flume | 0.11.1 | Apache-2.0/MIT |
| fnv | 1.0.7 | Apache-2.0 / MIT |
| foldhash | 0.1.5 | Zlib |
| foreign-types | 0.3.2 | MIT/Apache-2.0 |
| foreign-types-shared | 0.1.1 | MIT/Apache-2.0 |
| form_urlencoded | 1.2.3 | MIT OR Apache-2.0 |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 |
| futures-core | 0.3.34 | MIT OR Apache-2.0 |
| futures-executor | 0.3.34 | MIT OR Apache-2.0 |
| futures-intrusive | 0.5.0 | MIT OR Apache-2.0 |
| futures-io | 0.3.34 | MIT OR Apache-2.0 |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 |
| futures-task | 0.3.34 | MIT OR Apache-2.0 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 |
| generic-array | 0.14.7 | MIT |
| getrandom | 0.2.17 | MIT OR Apache-2.0 |
| getrandom | 0.3.4 | MIT OR Apache-2.0 |
| getrandom | 0.4.3 | MIT OR Apache-2.0 |
| ghash | 0.5.1 | Apache-2.0 OR MIT |
| glob | 0.3.4 | MIT OR Apache-2.0 |
| group | 0.14.0 | MIT/Apache-2.0 |
| hashbrown | 0.15.5 | MIT OR Apache-2.0 |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 |
| hashlink | 0.10.0 | MIT OR Apache-2.0 |
| heck | 0.5.0 | MIT OR Apache-2.0 |
| hex | 0.4.3 | MIT OR Apache-2.0 |
| hkdf | 0.12.4 | MIT OR Apache-2.0 |
| hmac | 0.12.1 | MIT OR Apache-2.0 |
| hmac | 0.13.0 | MIT OR Apache-2.0 |
| home | 0.5.12 | MIT OR Apache-2.0 |
| hostname | 0.4.2 | MIT |
| http | 1.6.0 | MIT OR Apache-2.0 |
| http-body | 1.1.0 | MIT |
| http-body-util | 0.1.5 | MIT |
| httparse | 1.10.1 | MIT OR Apache-2.0 |
| httpdate | 1.0.3 | MIT OR Apache-2.0 |
| hybrid-array | 0.4.15 | MIT OR Apache-2.0 |
| hyper | 1.13.0 | MIT |
| hyper-rustls | 0.27.10 | Apache-2.0 OR ISC OR MIT |
| hyper-util | 0.1.21 | MIT |
| iana-time-zone | 0.1.65 | MIT OR Apache-2.0 |
| iana-time-zone-haiku | 0.1.2 | MIT OR Apache-2.0 |
| icu_collections | 2.4.0 | Unicode-3.0 |
| icu_locale_core | 2.4.0 | Unicode-3.0 |
| icu_normalizer | 2.4.0 | Unicode-3.0 |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 |
| icu_properties | 2.4.0 | Unicode-3.0 |
| icu_properties_data | 2.4.0 | Unicode-3.0 |
| icu_provider | 2.4.0 | Unicode-3.0 |
| ident_case | 1.0.1 | MIT/Apache-2.0 |
| idna | 1.1.0 | MIT OR Apache-2.0 |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT |
| indexmap | 2.14.2 | Apache-2.0 OR MIT |
| inout | 0.1.4 | MIT OR Apache-2.0 |
| inout | 0.2.6 | MIT OR Apache-2.0 |
| ipnet | 2.12.3 | MIT OR Apache-2.0 |
| itertools | 0.13.0 | MIT OR Apache-2.0 |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| js-sys | 0.3.107 | MIT OR Apache-2.0 |
| jsonwebtoken | 12.0.0 | MIT |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 |
| lettre | 0.11.26 | MIT |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| libloading | 0.8.9 | ISC |
| libm | 0.2.16 | MIT |
| libredox | 0.1.25 | MIT |
| libsqlite3-sys | 0.30.1 | MIT |
| libxml | 0.3.3 | MIT |
| litemap | 0.8.3 | Unicode-3.0 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| lopdf | 0.48.0 | MIT |
| lru-slab | 0.1.3 | MIT OR Apache-2.0 OR Zlib |
| matchers | 0.2.0 | MIT |
| matchit | 0.8.4 | MIT AND BSD-3-Clause |
| md-5 | 0.10.6 | MIT OR Apache-2.0 |
| md-5 | 0.11.0 | MIT OR Apache-2.0 |
| memchr | 2.8.3 | Unlicense OR MIT |
| mime | 0.3.18 | MIT OR Apache-2.0 |
| mime_guess | 2.0.5 | MIT |
| minimal-lexical | 0.2.1 | MIT/Apache-2.0 |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| mio | 1.2.5 | MIT |
| multer | 3.1.0 | MIT |
| multiversion_no_op | 1.0.0 | Apache-2.0 OR MIT |
| nix | 0.32.0 | MIT |
| nom | 7.1.3 | MIT |
| nom | 8.0.0 | MIT |
| nu-ansi-term | 0.50.3 | MIT |
| num-bigint-dig | 0.8.6 | MIT/Apache-2.0 |
| num-integer | 0.1.47 | MIT OR Apache-2.0 |
| num-iter | 0.1.46 | MIT OR Apache-2.0 |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |
| opaque-debug | 0.3.1 | MIT OR Apache-2.0 |
| openssl | 0.10.82 | Apache-2.0 |
| openssl-macros | 0.1.1 | MIT/Apache-2.0 |
| openssl-probe | 0.1.6 | MIT/Apache-2.0 |
| openssl-sys | 0.9.118 | MIT |
| p256 | 0.14.0 | Apache-2.0 OR MIT |
| p384 | 0.14.0 | Apache-2.0 OR MIT |
| parking | 2.2.1 | Apache-2.0 OR MIT |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 |
| password-hash | 0.5.0 | MIT OR Apache-2.0 |
| pem-rfc7468 | 0.7.0 | Apache-2.0 OR MIT |
| pem-rfc7468 | 1.0.0 | Apache-2.0 OR MIT |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT |
| pkcs1 | 0.7.5 | Apache-2.0 OR MIT |
| pkcs1 | 0.8.0 | Apache-2.0 OR MIT |
| pkcs8 | 0.10.2 | Apache-2.0 OR MIT |
| pkcs8 | 0.11.0 | Apache-2.0 OR MIT |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 |
| plain | 0.2.3 | MIT/Apache-2.0 |
| png | 0.18.1 | MIT OR Apache-2.0 |
| polyval | 0.6.2 | Apache-2.0 OR MIT |
| potential_utf | 0.1.6 | Unicode-3.0 |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 |
| prettyplease | 0.2.37 | MIT OR Apache-2.0 |
| primefield | 0.14.0 | Apache-2.0 OR MIT |
| primeorder | 0.14.0 | Apache-2.0 OR MIT |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quick-xml | 0.41.0 | MIT |
| quinn | 0.11.12 | MIT OR Apache-2.0 |
| quinn-proto | 0.11.19 | MIT OR Apache-2.0 |
| quinn-udp | 0.5.16 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| quoted_printable | 0.5.2 | 0BSD |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| rand | 0.10.4 | MIT OR Apache-2.0 |
| rand | 0.8.8 | MIT OR Apache-2.0 |
| rand | 0.9.5 | MIT OR Apache-2.0 |
| rand_chacha | 0.3.1 | MIT OR Apache-2.0 |
| rand_chacha | 0.9.0 | MIT OR Apache-2.0 |
| rand_core | 0.10.1 | MIT OR Apache-2.0 |
| rand_core | 0.6.4 | MIT OR Apache-2.0 |
| rand_core | 0.9.5 | MIT OR Apache-2.0 |
| rand_pcg | 0.10.3 | MIT OR Apache-2.0 |
| rangemap | 1.9.0 | MIT/Apache-2.0 |
| redox_syscall | 0.5.18 | MIT |
| redox_syscall | 0.9.5 | MIT |
| regex | 1.13.2 | MIT OR Apache-2.0 |
| regex-automata | 0.4.19 | MIT OR Apache-2.0 |
| regex-syntax | 0.8.12 | MIT OR Apache-2.0 |
| reqwest | 0.12.28 | MIT OR Apache-2.0 |
| rfc6979 | 0.6.0 | Apache-2.0 OR MIT |
| ring | 0.17.14 | Apache-2.0 AND ISC |
| rsa | 0.10.0 | MIT OR Apache-2.0 |
| rsa | 0.9.10 | MIT OR Apache-2.0 |
| rust_decimal | 1.43.0 | MIT |
| rust_xlsxwriter | 0.105.0 | MIT OR Apache-2.0 |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 |
| rustls | 0.23.47 | Apache-2.0 OR ISC OR MIT |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 |
| rustls-webpki | 0.103.17 | ISC |
| rustversion | 1.0.23 | MIT OR Apache-2.0 |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| samael | 0.0.22 | MIT |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| sec1 | 0.8.1 | Apache-2.0 OR MIT |
| semver | 1.0.28 | MIT OR Apache-2.0 |
| serde | 1.0.229 | MIT OR Apache-2.0 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | MIT OR Apache-2.0 |
| serde_path_to_error | 0.1.20 | MIT OR Apache-2.0 |
| serde_urlencoded | 0.7.1 | MIT/Apache-2.0 |
| serdect | 0.4.3 | Apache-2.0 OR MIT |
| sha1 | 0.10.7 | MIT OR Apache-2.0 |
| sha2 | 0.10.9 | MIT OR Apache-2.0 |
| sha2 | 0.11.3 | MIT OR Apache-2.0 |
| sharded-slab | 0.1.7 | MIT |
| shlex | 1.3.0 | MIT OR Apache-2.0 |
| shlex | 2.0.1 | MIT OR Apache-2.0 |
| signal-hook-registry | 1.4.8 | MIT OR Apache-2.0 |
| signature | 2.2.0 | Apache-2.0 OR MIT |
| signature | 3.0.0 | Apache-2.0 OR MIT |
| simd-adler32 | 0.3.10 | MIT |
| simdutf8 | 0.1.5 | MIT OR Apache-2.0 |
| slab | 0.4.12 | MIT |
| smallvec | 1.16.6 | MIT OR Apache-2.0 |
| socket2 | 0.6.5 | MIT OR Apache-2.0 |
| spin | 0.9.9 | MIT |
| spki | 0.7.3 | Apache-2.0 OR MIT |
| spki | 0.8.1 | Apache-2.0 OR MIT |
| sqlx | 0.8.6 | MIT OR Apache-2.0 |
| sqlx-core | 0.8.6 | MIT OR Apache-2.0 |
| sqlx-macros | 0.8.6 | MIT OR Apache-2.0 |
| sqlx-macros-core | 0.8.6 | MIT OR Apache-2.0 |
| sqlx-mysql | 0.8.6 | MIT OR Apache-2.0 |
| sqlx-postgres | 0.8.6 | MIT OR Apache-2.0 |
| sqlx-sqlite | 0.8.6 | MIT OR Apache-2.0 |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 |
| stringprep | 0.1.5 | MIT/Apache-2.0 |
| strsim | 0.11.1 | MIT |
| subtle | 2.6.1 | BSD-3-Clause |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| sync_wrapper | 1.0.2 | Apache-2.0 |
| synstructure | 0.14.0 | MIT |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| thread_local | 1.1.10 | MIT OR Apache-2.0 |
| tinystr | 0.8.5 | Unicode-3.0 |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| tokio | 1.54.1 | MIT |
| tokio-macros | 2.7.2 | MIT |
| tokio-rustls | 0.26.6 | MIT OR Apache-2.0 |
| tokio-stream | 0.1.19 | MIT |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_edit | 0.25.21+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_parser | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 |
| totp-rs | 5.7.2 | MIT |
| tower | 0.5.3 | MIT |
| tower-http | 0.6.11 | MIT |
| tower-layer | 0.3.3 | MIT |
| tower-service | 0.3.3 | MIT |
| tracing | 0.1.44 | MIT |
| tracing-attributes | 0.1.31 | MIT |
| tracing-core | 0.1.36 | MIT |
| tracing-log | 0.2.0 | MIT |
| tracing-serde | 0.2.0 | MIT |
| tracing-subscriber | 0.3.23 | MIT |
| try-lock | 0.2.5 | MIT |
| typed-path | 0.13.0 | MIT OR Apache-2.0 |
| typenum | 1.20.1 | MIT OR Apache-2.0 |
| unicase | 2.10.0 | MIT OR Apache-2.0 |
| unicode-bidi | 0.3.18 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-normalization | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-properties | 0.1.5 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| universal-hash | 0.5.1 | MIT OR Apache-2.0 |
| untrusted | 0.9.0 | ISC |
| url | 2.5.9 | MIT OR Apache-2.0 |
| urlencoding | 2.1.3 | MIT |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT |
| utf_types | 1.0.0 | Apache-2.0 OR MIT |
| uuid | 1.29.3 | Apache-2.0 OR MIT |
| valuable | 0.1.1 | MIT |
| vcpkg | 0.2.15 | MIT/Apache-2.0 |
| version_check | 0.9.5 | MIT/Apache-2.0 |
| want | 0.3.2 | MIT |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| wasip2 | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| wasite | 0.1.0 | Apache-2.0 OR BSL-1.0 OR MIT |
| wasm-bindgen | 0.2.130 | MIT OR Apache-2.0 |
| wasm-bindgen-futures | 0.4.80 | MIT OR Apache-2.0 |
| wasm-bindgen-macro | 0.2.130 | MIT OR Apache-2.0 |
| wasm-bindgen-macro-support | 0.2.130 | MIT OR Apache-2.0 |
| wasm-bindgen-shared | 0.2.130 | MIT OR Apache-2.0 |
| web-sys | 0.3.107 | MIT OR Apache-2.0 |
| web-time | 1.1.0 | MIT OR Apache-2.0 |
| webpki-roots | 0.26.11 | CDLA-Permissive-2.0 |
| webpki-roots | 1.0.12 | CDLA-Permissive-2.0 |
| weezl | 0.2.1 | MIT OR Apache-2.0 |
| whoami | 1.6.1 | Apache-2.0 OR BSL-1.0 OR MIT |
| windows-core | 0.62.2 | MIT OR Apache-2.0 |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-result | 0.4.1 | MIT OR Apache-2.0 |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 |
| windows-sys | 0.48.0 | MIT OR Apache-2.0 |
| windows-sys | 0.52.0 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| windows-targets | 0.48.5 | MIT OR Apache-2.0 |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 |
| windows_aarch64_gnullvm | 0.48.5 | MIT OR Apache-2.0 |
| windows_aarch64_gnullvm | 0.52.6 | MIT OR Apache-2.0 |
| windows_aarch64_msvc | 0.48.5 | MIT OR Apache-2.0 |
| windows_aarch64_msvc | 0.52.6 | MIT OR Apache-2.0 |
| windows_i686_gnu | 0.48.5 | MIT OR Apache-2.0 |
| windows_i686_gnu | 0.52.6 | MIT OR Apache-2.0 |
| windows_i686_gnullvm | 0.52.6 | MIT OR Apache-2.0 |
| windows_i686_msvc | 0.48.5 | MIT OR Apache-2.0 |
| windows_i686_msvc | 0.52.6 | MIT OR Apache-2.0 |
| windows_x86_64_gnu | 0.48.5 | MIT OR Apache-2.0 |
| windows_x86_64_gnu | 0.52.6 | MIT OR Apache-2.0 |
| windows_x86_64_gnullvm | 0.48.5 | MIT OR Apache-2.0 |
| windows_x86_64_gnullvm | 0.52.6 | MIT OR Apache-2.0 |
| windows_x86_64_msvc | 0.48.5 | MIT OR Apache-2.0 |
| windows_x86_64_msvc | 0.52.6 | MIT OR Apache-2.0 |
| winnow | 1.0.5 | MIT |
| wit-bindgen | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| wnaf | 0.14.1 | Apache-2.0 OR MIT |
| writeable | 0.6.4 | Unicode-3.0 |
| yoke | 0.8.4 | Unicode-3.0 |
| yoke-derive | 0.8.4 | Unicode-3.0 |
| zerocopy | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerocopy-derive | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerofrom | 0.1.8 | Unicode-3.0 |
| zerofrom-derive | 0.1.8 | Unicode-3.0 |
| zeroize | 1.9.2 | Apache-2.0 OR MIT |
| zeroize_derive | 1.5.0 | Apache-2.0 OR MIT |
| zerotrie | 0.2.5 | Unicode-3.0 |
| zerovec | 0.11.9 | Unicode-3.0 |
| zerovec-derive | 0.11.7 | Unicode-3.0 |
| zip | 9.9.0 | MIT |
| zlib-rs | 0.6.9 | Zlib |
| zmij | 1.0.23 | MIT |
| zopfli | 0.8.4 | Apache-2.0 |

## Full list — JavaScript

| Component | Package | Version | Licence |
|---|---|---|---|
| collab-server | @hocuspocus/common | 4.11.0 | MIT |
| collab-server | @hocuspocus/provider | 4.11.0 | MIT |
| collab-server | @hocuspocus/server | 4.9.0 | MIT |
| collab-server | @lifeomic/attempt | 3.1.0 | MIT |
| collab-server | async-mutex | 0.5.0 | MIT |
| collab-server | crossws | 0.4.17 | MIT |
| collab-server | isomorphic.js | 0.2.5 | MIT |
| collab-server | kleur | 4.1.5 | MIT |
| collab-server | lib0 | 0.2.120 | MIT |
| collab-server | orderedmap | 2.1.1 | MIT |
| collab-server | prosemirror-model | 1.25.13 | MIT |
| collab-server | prosemirror-state | 1.4.4 | MIT |
| collab-server | prosemirror-transform | 1.12.8 | MIT |
| collab-server | prosemirror-view | 1.44.1 | MIT |
| collab-server | tslib | 2.9.1 | 0BSD |
| collab-server | ws | 8.23.4 | MIT |
| collab-server | y-prosemirror | 1.3.7 | MIT |
| collab-server | y-protocols | 1.0.7 | MIT |
| collab-server | yjs | 13.6.33 | MIT |
| frontend | @floating-ui/core | 1.8.0 | MIT |
| frontend | @floating-ui/dom | 1.8.0 | MIT |
| frontend | @floating-ui/utils | 0.2.12 | MIT |
| frontend | @hocuspocus/common | 4.9.0 | MIT |
| frontend | @hocuspocus/provider | 4.9.0 | MIT |
| frontend | @img/colour | 1.1.0 | MIT |
| frontend | @img/sharp-libvips-linux-arm64 | 1.3.5 | LGPL-3.0-or-later |
| frontend | @img/sharp-linux-arm64 | 0.35.6 | Apache-2.0 |
| frontend | @lifeomic/attempt | 3.1.0 | MIT |
| frontend | @napi-rs/canvas | 1.2.1 | MIT |
| frontend | @napi-rs/canvas-linux-arm64-gnu | 1.2.1 | MIT |
| frontend | @next/env | 16.5.0 | MIT |
| frontend | @next/safe-image-optimization | 0.0.5 | MIT |
| frontend | @next/safe-image-optimization-linux-arm64-gnu | 0.0.5 | MIT |
| frontend | @next/swc-linux-arm64-gnu | 16.5.0 | MIT |
| frontend | @swc/helpers | 0.5.24 | Apache-2.0 |
| frontend | @tiptap/core | 3.35.2 | MIT |
| frontend | @tiptap/extension-audio | 3.35.3 | MIT |
| frontend | @tiptap/extension-blockquote | 3.35.2 | MIT |
| frontend | @tiptap/extension-bold | 3.35.2 | MIT |
| frontend | @tiptap/extension-bubble-menu | 3.35.2 | MIT |
| frontend | @tiptap/extension-bullet-list | 3.35.2 | MIT |
| frontend | @tiptap/extension-code | 3.35.2 | MIT |
| frontend | @tiptap/extension-code-block | 3.35.2 | MIT |
| frontend | @tiptap/extension-code-block-lowlight | 3.35.2 | MIT |
| frontend | @tiptap/extension-collaboration | 3.35.2 | MIT |
| frontend | @tiptap/extension-collaboration-caret | 3.35.2 | MIT |
| frontend | @tiptap/extension-color | 3.35.2 | MIT |
| frontend | @tiptap/extension-details | 3.35.2 | MIT |
| frontend | @tiptap/extension-document | 3.35.2 | MIT |
| frontend | @tiptap/extension-drag-handle | 3.35.2 | MIT |
| frontend | @tiptap/extension-drag-handle-react | 3.35.2 | MIT |
| frontend | @tiptap/extension-dropcursor | 3.35.2 | MIT |
| frontend | @tiptap/extension-emoji | 3.35.2 | MIT |
| frontend | @tiptap/extension-file-handler | 3.35.2 | MIT |
| frontend | @tiptap/extension-floating-menu | 3.35.2 | MIT |
| frontend | @tiptap/extension-gapcursor | 3.35.2 | MIT |
| frontend | @tiptap/extension-hard-break | 3.35.2 | MIT |
| frontend | @tiptap/extension-heading | 3.35.2 | MIT |
| frontend | @tiptap/extension-highlight | 3.35.2 | MIT |
| frontend | @tiptap/extension-horizontal-rule | 3.35.2 | MIT |
| frontend | @tiptap/extension-image | 3.35.2 | MIT |
| frontend | @tiptap/extension-invisible-characters | 3.35.2 | MIT |
| frontend | @tiptap/extension-italic | 3.35.2 | MIT |
| frontend | @tiptap/extension-link | 3.35.2 | MIT |
| frontend | @tiptap/extension-list | 3.35.2 | MIT |
| frontend | @tiptap/extension-list-item | 3.35.2 | MIT |
| frontend | @tiptap/extension-list-keymap | 3.35.2 | MIT |
| frontend | @tiptap/extension-mathematics | 3.35.2 | MIT |
| frontend | @tiptap/extension-mention | 3.35.2 | MIT |
| frontend | @tiptap/extension-node-range | 3.35.2 | MIT |
| frontend | @tiptap/extension-ordered-list | 3.35.2 | MIT |
| frontend | @tiptap/extension-paragraph | 3.35.2 | MIT |
| frontend | @tiptap/extension-placeholder | 3.35.2 | MIT |
| frontend | @tiptap/extension-ruby-text | 3.35.3 | MIT |
| frontend | @tiptap/extension-strike | 3.35.2 | MIT |
| frontend | @tiptap/extension-subscript | 3.35.2 | MIT |
| frontend | @tiptap/extension-superscript | 3.35.2 | MIT |
| frontend | @tiptap/extension-table | 3.35.2 | MIT |
| frontend | @tiptap/extension-table-of-contents | 3.35.2 | MIT |
| frontend | @tiptap/extension-text | 3.35.2 | MIT |
| frontend | @tiptap/extension-text-align | 3.35.2 | MIT |
| frontend | @tiptap/extension-text-style | 3.35.2 | MIT |
| frontend | @tiptap/extension-twitch | 3.35.3 | MIT |
| frontend | @tiptap/extension-typography | 3.35.2 | MIT |
| frontend | @tiptap/extension-underline | 3.35.2 | MIT |
| frontend | @tiptap/extension-unique-id | 3.35.2 | MIT |
| frontend | @tiptap/extension-youtube | 3.35.2 | MIT |
| frontend | @tiptap/extensions | 3.35.2 | MIT |
| frontend | @tiptap/markdown | 3.35.3 | MIT |
| frontend | @tiptap/pm | 3.35.2 | MIT |
| frontend | @tiptap/react | 3.35.2 | MIT |
| frontend | @tiptap/starter-kit | 3.35.2 | MIT |
| frontend | @tiptap/suggestion | 3.35.2 | MIT |
| frontend | @tiptap/y-tiptap | 3.3.1 | MIT |
| frontend | @types/d3-color | 3.1.3 | MIT |
| frontend | @types/d3-drag | 3.0.7 | MIT |
| frontend | @types/d3-interpolate | 3.0.4 | MIT |
| frontend | @types/d3-selection | 3.0.14 | MIT |
| frontend | @types/d3-transition | 3.0.9 | MIT |
| frontend | @types/d3-zoom | 3.0.9 | MIT |
| frontend | @types/hast | 3.0.5 | MIT |
| frontend | @types/node | 26.6.11 | MIT |
| frontend | @types/react | 19.3.3 | MIT |
| frontend | @types/react-dom | 19.3.0 | MIT |
| frontend | @types/unist | 3.0.3 | MIT |
| frontend | @types/use-sync-external-store | 0.0.6 | MIT |
| frontend | @xmldom/xmldom | 0.8.15 | MIT |
| frontend | @xyflow/react | 12.12.1 | MIT |
| frontend | @xyflow/system | 0.0.84 | MIT |
| frontend | argparse | 1.0.10 | MIT |
| frontend | base64-js | 1.5.1 | MIT |
| frontend | baseline-browser-mapping | 2.11.42 | Apache-2.0 |
| frontend | caniuse-lite | 1.0.30001829 | CC-BY-4.0 |
| frontend | classcat | 5.0.5 | MIT |
| frontend | client-only | 0.0.1 | MIT |
| frontend | commander | 8.3.0 | MIT |
| frontend | core-util-is | 1.0.3 | MIT |
| frontend | csstype | 3.2.4 | MIT |
| frontend | d3-color | 3.1.1 | ISC |
| frontend | d3-dispatch | 3.0.2 | ISC |
| frontend | d3-drag | 3.0.1 | ISC |
| frontend | d3-ease | 3.0.2 | BSD-3-Clause |
| frontend | d3-interpolate | 3.0.2 | ISC |
| frontend | d3-selection | 3.0.1 | ISC |
| frontend | d3-timer | 3.0.2 | ISC |
| frontend | d3-transition | 3.0.2 | ISC |
| frontend | d3-zoom | 3.0.1 | ISC |
| frontend | dequal | 2.0.3 | MIT |
| frontend | detect-libc | 2.1.2 | Apache-2.0 |
| frontend | devlop | 1.1.0 | MIT |
| frontend | dingbat-to-unicode | 1.0.2 | BSD-2-Clause |
| frontend | docx | 9.16.2 | MIT |
| frontend | duck | 0.1.12 | BSD |
| frontend | emoji-regex | 10.6.0 | MIT |
| frontend | emojibase | 18.0.0 | MIT |
| frontend | emojibase-data | 17.0.0 | MIT |
| frontend | fast-equals | 5.4.7 | MIT |
| frontend | fflate | 0.8.3 | MIT |
| frontend | highlight.js | 11.11.2 | BSD-3-Clause |
| frontend | immediate | 3.0.6 | MIT |
| frontend | inherits | 2.0.4 | ISC |
| frontend | is-emoji-supported | 0.0.5 | MIT |
| frontend | isarray | 1.0.0 | MIT |
| frontend | isomorphic.js | 0.2.5 | MIT |
| frontend | jszip | 3.10.2 | (MIT OR GPL-3.0-or-later) |
| frontend | katex | 0.16.47 | MIT |
| frontend | lib0 | 0.2.120 | MIT |
| frontend | lie | 3.3.0 | MIT |
| frontend | linkifyjs | 4.4.0 | MIT |
| frontend | lop | 0.4.2 | BSD-2-Clause |
| frontend | lowlight | 3.3.0 | MIT |
| frontend | lucide-react | 1.87.0 | ISC |
| frontend | mammoth | 1.13.0 | BSD-2-Clause |
| frontend | marked | 17.0.6 | MIT |
| frontend | nanoid | 3.3.20 | MIT |
| frontend | nanoid | 6.0.2 | MIT |
| frontend | next | 16.5.0 | MIT |
| frontend | option | 0.2.4 | BSD-2-Clause |
| frontend | orderedmap | 2.1.1 | MIT |
| frontend | pako | 1.0.11 | (MIT AND Zlib) |
| frontend | pdfjs-dist | 6.5.438 | Apache-2.0 |
| frontend | picocolors | 1.1.1 | ISC |
| frontend | postcss | 8.5.23 | MIT |
| frontend | process-nextick-args | 2.0.1 | MIT |
| frontend | prosemirror-changeset | 2.4.6 | MIT |
| frontend | prosemirror-commands | 1.7.2 | MIT |
| frontend | prosemirror-dropcursor | 1.8.4 | MIT |
| frontend | prosemirror-gapcursor | 1.4.1 | MIT |
| frontend | prosemirror-history | 1.5.2 | MIT |
| frontend | prosemirror-inputrules | 1.7.0 | MIT |
| frontend | prosemirror-keymap | 1.2.3 | MIT |
| frontend | prosemirror-model | 1.25.13 | MIT |
| frontend | prosemirror-schema-list | 1.6.1 | MIT |
| frontend | prosemirror-state | 1.4.4 | MIT |
| frontend | prosemirror-tables | 1.8.5 | MIT |
| frontend | prosemirror-transform | 1.12.7 | MIT |
| frontend | prosemirror-view | 1.44.0 | MIT |
| frontend | react | 19.2.1 | MIT |
| frontend | react-dom | 19.2.1 | MIT |
| frontend | readable-stream | 2.3.8 | MIT |
| frontend | rope-sequence | 1.3.4 | MIT |
| frontend | safe-buffer | 5.1.2 | MIT |
| frontend | scheduler | 0.27.0 | MIT |
| frontend | semver | 7.8.6 | ISC |
| frontend | setimmediate | 1.0.5 | MIT |
| frontend | sharp | 0.35.6 | Apache-2.0 |
| frontend | source-map-js | 1.3.0 | BSD-3-Clause |
| frontend | sprintf-js | 1.0.3 | BSD-3-Clause |
| frontend | string_decoder | 1.1.1 | MIT |
| frontend | styled-jsx | 5.1.6 | MIT |
| frontend | underscore | 1.13.8 | MIT |
| frontend | undici-types | 8.9.0 | MIT |
| frontend | use-sync-external-store | 1.7.0 | MIT |
| frontend | util-deprecate | 1.0.2 | MIT |
| frontend | uuid | 14.0.3 | MIT |
| frontend | w3c-keyname | 2.2.8 | MIT |
| frontend | xmlbuilder | 10.1.1 | MIT |
| frontend | y-protocols | 1.0.7 | MIT |
| frontend | yjs | 13.6.33 | MIT |
| frontend | zustand | 4.5.7 | MIT |

## Design patterns adapted (no code vendored)

- **Cerberus** responsive email patterns (MIT, © Ted Goas, https://github.com/emailmonday/Cerberus) were adapted in `backend/src/emailrender.rs`: table layout, hidden preheader, fluid-hybrid columns and bulletproof buttons. The themes and copy are our own.
