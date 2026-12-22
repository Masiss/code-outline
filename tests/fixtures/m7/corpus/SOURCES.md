# M7 frozen real-world corpus and conformance fixtures

Frozen before any M7 implementation or candidate parser runs. Real-world files are copied byte-for-byte from local pinned package/source snapshots. Conformance fixtures are checked-in source inputs validated by independent syntax oracles.

## Real-world provenance

- `rust` `lib.rs` (copied to corpus) sha256 `5dda3b4b15ece83c279896c3eaadbf612f892e86a98ff5241e924d2b00b91824` (16698 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dirs-6.0.0/src/lib.rs`, license `MIT OR Apache-2.0`
- `rust` `lin.rs` (copied to corpus) sha256 `d0945677b631591374b2fcdd61947d85c5ed3ef0ecc871132ef96b9d3bfa1ac0` (2248 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dirs-6.0.0/src/lin.rs`, license `MIT OR Apache-2.0`
- `rust` `mac.rs` (copied to corpus) sha256 `40de270051a116ca35f95f065db3a5d8020bc911619846a9a67c222973b2e5ad` (1610 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dirs-6.0.0/src/mac.rs`, license `MIT OR Apache-2.0`
- `rust` `win.rs` (copied to corpus) sha256 `c0cea4d16f96e4eb5399c5515b0124e8f32e413984b9ea5c46de20ec3982f296` (1522 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dirs-6.0.0/src/win.rs`, license `MIT OR Apache-2.0`
- `rust` `lib.rs` (copied to corpus) sha256 `b519e22cfb5ccc4b307aed57f67a66641660f2b29496f00db761b7c49307e2dd` (6388 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dirs-sys-0.5.0/src/lib.rs`, license `MIT OR Apache-2.0`
- `rust` `xdg_user_dirs.rs` (copied to corpus) sha256 `4b02f72e6b1868fbe76ce910edb53130a4712e5ff9e61801d8719aaa81f7a617` (9155 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dirs-sys-0.5.0/src/xdg_user_dirs.rs`, license `MIT OR Apache-2.0`
- `rust` `lib.rs` (copied to corpus) sha256 `c4034868e7f7b5c03848a735589081bc763f62f6fe8eb4175873c97db1f855a3` (2777 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/memoffset-0.9.1/src/lib.rs`, license `MIT`
- `rust` `offset_of.rs` (copied to corpus) sha256 `fdd36253329210293cc867d7fb0a5bca2ec7f12befa9a30c88b85932ead4cd34` (12256 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/memoffset-0.9.1/src/offset_of.rs`, license `MIT`
- `rust` `lib.rs` (copied to corpus) sha256 `5a0a1fb2ca896a06bcbc32024c8fe64be682170585be6313ba3ff2a87672d1fc` (2397 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/option-ext-0.2.0/src/lib.rs`, license `MPL-2.0`
- `rust` `lib.rs` (copied to corpus) sha256 `161f74913ee618b6b059360122c5ca500c8f5d8521014ad06b558693e3a4f7d3` (3662 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/utf8parse-0.2.2/src/lib.rs`, license `Apache-2.0 OR MIT`
- `rust` `types.rs` (copied to corpus) sha256 `09b93214394da3520ed7829a878d1bd37e067e0cd489e7437e16fce202896067` (3740 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/utf8parse-0.2.2/src/types.rs`, license `Apache-2.0 OR MIT`
- `rust` `core_lazy.rs` (copied to corpus) sha256 `dfb195f44a62b19a32542297edfd281bc40837e48905603dfec20d62b12711d0` (830 bytes), source `/home/masis/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lazy_static-1.5.0/src/core_lazy.rs`, license `MIT OR Apache-2.0`
- `typescript` `index.d.ts` (copied to corpus) sha256 `f3f76db6e76bc76d13cc4bfa10e1f74390b8ebe279535f62243e8d8acd919314` (6918 bytes), source `/home/masis/src/zvec-grep/node_modules/chalk/source/index.d.ts`, license `MIT`
- `typescript` `index.d.ts` (copied to corpus) sha256 `49eddbd0f3d5fd1e20eb5c60debe696b6285fdaa31de846a2fc2b63e5c025a17` (5186 bytes), source `/home/masis/src/zvec-grep/node_modules/ansi-styles/index.d.ts`, license `MIT`
- `typescript` `env-var.d.ts` (copied to corpus) sha256 `88c47ac4fac4df200dac84a0a0f2c6407e871dc077d7de1acbae790670e3283d` (12901 bytes), source `/home/masis/src/zvec-grep/node_modules/env-var/env-var.d.ts`, license `MIT`
- `typescript` `index.d.ts` (copied to corpus) sha256 `d30cd3d503acba1135d7c44358cfe76071d7973b5c898310b926ad5b525cb078` (3018 bytes), source `/home/masis/src/zvec-grep/node_modules/ci-info/index.d.ts`, license `MIT`
- `typescript` `index.d.ts` (copied to corpus) sha256 `461f5886f7cb604443d2a5865466d838e75efa24845ed9c9d0c0eecf2c88b0a1` (3762 bytes), source `/home/masis/src/zvec-grep/node_modules/find-up/index.d.ts`, license `MIT`
- `typescript` `index.d.ts` (copied to corpus) sha256 `b85d57f7dfd39ab2b001ecc3312dfa05259192683a81880749cbca3b28772e42` (2015 bytes), source `/home/masis/src/zvec-grep/node_modules/cli-spinners/index.d.ts`, license `MIT`
- `typescript` `core.d.ts` (copied to corpus) sha256 `90c1030cb345dbbde1df0c5e7333125307b422c78cbb74dc824eb89d1f7f64e0` (7095 bytes), source `/home/masis/src/zvec-grep/node_modules/@huggingface/transformers/types/utils/core.d.ts`, license `Apache-2.0`
- `typescript` `data-structures.d.ts` (copied to corpus) sha256 `420c67687eeac9d4db2e4773bc91f1f943d79afe11551d217570d4b066f79ac8` (10338 bytes), source `/home/masis/src/zvec-grep/node_modules/@huggingface/transformers/types/utils/data-structures.d.ts`, license `Apache-2.0`
- `typescript` `ast.d.ts` (copied to corpus) sha256 `311e7e15ba20a454cbd9e2e0be2800b1f9f1509418704f9b8165b5b936c746d5` (6617 bytes), source `/home/masis/src/zvec-grep/node_modules/@huggingface/jinja/dist/ast.d.ts`, license `Apache-2.0`
- `typescript` `hfs.d.ts` (copied to corpus) sha256 `dd63da9989f231b09ea4b690051c7891c72b6548e911124b219fa6c38b91a8cc` (13528 bytes), source `/home/masis/src/zvec-grep/node_modules/@humanfs/core/dist/hfs.d.ts`, license `Apache-2.0`
- `typescript` `index.d.ts` (copied to corpus) sha256 `84870c650086e731babff3a3c5b525bc1908576c1ec474aac75efa90aa97a057` (12613 bytes), source `/home/masis/src/zvec-grep/node_modules/@eslint/plugin-kit/dist/esm/index.d.ts`, license `Apache-2.0`
- `typescript` `index.d.ts` (copied to corpus) sha256 `9e76d254565a7f4e124596503f14cd093e825007ec8618613be58259d8af0618` (5695 bytes), source `/home/masis/src/zvec-grep/node_modules/@eslint/object-schema/dist/esm/index.d.ts`, license `Apache-2.0`
- `csharp` `Microsoft.NET.Test.Sdk.Program.cs` (copied to corpus) sha256 `d66f12f9433816a8c7dc1b2acb9e1010f5418f5eeb51e80f1df57aa1dcab8d8a` (218 bytes), source `/home/masis/.nuget/packages/microsoft.net.test.sdk/17.14.1/build/net8.0/Microsoft.NET.Test.Sdk.Program.cs`, license `MIT`
- `csharp` `Microsoft.NET.Test.Sdk.Program.cs` (copied to corpus) sha256 `d66f12f9433816a8c7dc1b2acb9e1010f5418f5eeb51e80f1df57aa1dcab8d8a` (218 bytes), source `/home/masis/.nuget/packages/microsoft.net.test.sdk/17.9.0/build/netcoreapp3.1/Microsoft.NET.Test.Sdk.Program.cs`, license `MIT`
- `csharp` `Microsoft.NET.Test.Sdk.Program.cs` (copied to corpus) sha256 `d66f12f9433816a8c7dc1b2acb9e1010f5418f5eeb51e80f1df57aa1dcab8d8a` (218 bytes), source `/home/masis/.nuget/packages/microsoft.net.test.sdk/17.8.0/build/netcoreapp3.1/Microsoft.NET.Test.Sdk.Program.cs`, license `MIT`
- `csharp` `DefaultRunnerReporters.cs` (copied to corpus) sha256 `e110bb9fe21ca6c3120a00382c773a086d62a008a0b0d2b76d08416f27d92bf2` (1018 bytes), source `/home/masis/.nuget/packages/xunit.v3.core.mtp-v1/3.2.2/_content/DefaultRunnerReporters.cs`, license `Apache-2.0`

## Conformance fixtures

- `tests/fixtures/m7/conformance/csharp/representative.cs` sha256 `4ff45014606cb6d4ead25d7b2f9ac9e450aae70db4ccacc862e7e9665f6b9206` (938 bytes)
- `tests/fixtures/m7/conformance/rust/representative.rs` sha256 `7223621b0161e95e6261998da035ac75aaa53b59e69e8f66a3cfe4b9667fda9b` (861 bytes)
- `tests/fixtures/m7/conformance/typescript/representative.ts` sha256 `919eb1a30f645cd24ee0cf182314508eacdaf4e2e8e9fda6a5f460c7c6e62976` (897 bytes)
