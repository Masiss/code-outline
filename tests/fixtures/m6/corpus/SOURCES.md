# M6 corpus v1 source provenance

Frozen before baseline/candidate parser runs. The corpus has exactly 20 files per frontend, five in each of four categories. Files are copied byte-for-byte; hashes below bind the checked-in fixture to the installed upstream source snapshot.

## Upstream source snapshots and licenses

| Language | Source release | Source root | License | License copy |
|---|---|---|---|---|
| JavaScript | npm 12.2.3, Node.js v26.8.2 parser oracle | `/usr/lib/node_modules/npm/lib` | Artistic-2.0 | `LICENSES/NPM-ARTISTIC-LICENSE` |
| Python | CPython 3.14.10 stdlib | `/usr/lib/python3.14` | PSF-2.0 | `LICENSES/CPYTHON-LICENSE.txt` |
| Go | Go 1.27.5 (`/usr/lib/go/VERSION`) | `/usr/lib/go/src` | BSD-3-Clause | `LICENSES/GO-BSD-LICENSE` |

The full installed source-version lines are `node v26.8.2`, `Python 3.14.10`, and `go1.27.5`. The compiler/parser checks use the same local language versions.

## Frozen files

| Language | Category | Upstream relative path | Fixture path | Bytes | SHA-256 |
|---|---|---|---|---:|---|
| javascript | core | `npm.js` | `tests/fixtures/m6/corpus/javascript/core/npm.js` | 17460 | `7142c67ca2a1de8c3d438bbbf717a39ec869e05a9f128627c14ead380ecac770` |
| javascript | core | `base-cmd.js` | `tests/fixtures/m6/corpus/javascript/core/base-cmd.js` | 15991 | `1bca82d776ce31d36d5460a965998e30858c39db0207df1fd1bd8e1fce0e81c2` |
| javascript | core | `arborist-cmd.js` | `tests/fixtures/m6/corpus/javascript/core/arborist-cmd.js` | 1628 | `042c5156b4683c768617d3ea76a39f395b27912cf94c0e6538bd6a72f6363652` |
| javascript | core | `lifecycle-cmd.js` | `tests/fixtures/m6/corpus/javascript/core/lifecycle-cmd.js` | 542 | `b50f4f3a2248905d87e11e162b1b068a40346fe3ae089908ba04938f9df57ef2` |
| javascript | core | `package-url-cmd.js` | `tests/fixtures/m6/corpus/javascript/core/package-url-cmd.js` | 1946 | `1efa73ae4c0e57260a5b7ea2ed2d3129500239ca1b57662db866480d25e9d11b` |
| javascript | cli | `cli/entry.js` | `tests/fixtures/m6/corpus/javascript/cli/entry.js` | 3020 | `c7256f02ac883b9142cade606570fb48bd0768969388a1a42913fd432d82ac3f` |
| javascript | cli | `cli/exit-handler.js` | `tests/fixtures/m6/corpus/javascript/cli/exit-handler.js` | 5230 | `e46eb255a1649669ceaddc9e074d94fae75fb5a875fc21ca385fc5bf33f6369d` |
| javascript | cli | `cli/validate-engines.js` | `tests/fixtures/m6/corpus/javascript/cli/validate-engines.js` | 1915 | `eb2770f8aef0656afa06b7512961b30a25636dfaed29cd0d842def07b95eeed7` |
| javascript | cli | `cli/update-notifier.js` | `tests/fixtures/m6/corpus/javascript/cli/update-notifier.js` | 3875 | `e91d75e236f1f9975f4f7ef5ddf424b8b60bf294c6d13d2b261088fd73e480f8` |
| javascript | cli | `commands/config.js` | `tests/fixtures/m6/corpus/javascript/cli/config.js` | 11779 | `0a1c190eb860b613bec06fd7d4cbc194f11232d5b508414de51f2c112c436d23` |
| javascript | commands | `commands/install.js` | `tests/fixtures/m6/corpus/javascript/commands/install.js` | 6470 | `0d90b3c7ff4e5fe28270d49feb31660002f83b7f2382838f00317f929c3b948b` |
| javascript | commands | `commands/ci.js` | `tests/fixtures/m6/corpus/javascript/commands/ci.js` | 6595 | `f592777c4270b6ecc2fb4abd4e81acfa78b490c79157ce2c4e446e44bb9ff983` |
| javascript | commands | `commands/publish.js` | `tests/fixtures/m6/corpus/javascript/commands/publish.js` | 11682 | `546d15c33d302b996451cb243921c770252cc82e160a2269b2061451b2801fbd` |
| javascript | commands | `commands/query.js` | `tests/fixtures/m6/corpus/javascript/commands/query.js` | 5090 | `6b9ba1038ccae2cb288b0ff661d83457857da6ce5caf23bbb5e19250b0504bee` |
| javascript | commands | `commands/run.js` | `tests/fixtures/m6/corpus/javascript/commands/run.js` | 6344 | `b7acdea61c0886f048d2b8c5ecbce1599416eec6ba5553ee21d77687f50ccf8c` |
| javascript | utilities | `utils/cmd-list.js` | `tests/fixtures/m6/corpus/javascript/utilities/cmd-list.js` | 2964 | `c1e5bd0cfb373df4db6027c2900be524f9cbbdd73e7fccdd779fb79e21758137` |
| javascript | utilities | `utils/error-message.js` | `tests/fixtures/m6/corpus/javascript/utilities/error-message.js` | 15798 | `7838999be58f3ab07c308ffb5d64623861b62a8f3ba6341b60b25bfbc2b9e3f8` |
| javascript | utilities | `utils/validate-lockfile.js` | `tests/fixtures/m6/corpus/javascript/utilities/validate-lockfile.js` | 5745 | `3dd52ee7b0d181e9ea89e8cb637158da5eb20941774d4572a2f0177f383778f6` |
| javascript | utilities | `utils/verify-signatures.js` | `tests/fixtures/m6/corpus/javascript/utilities/verify-signatures.js` | 12793 | `7c39ad2ca991d5edf6ddcd9623aea1ff1820007484e6e0bc6a422330df278b6c` |
| javascript | utilities | `utils/tar.js` | `tests/fixtures/m6/corpus/javascript/utilities/tar.js` | 3587 | `4e2b3f4dd2d35e3eb31fe27c91ca89798e832aa813db946c8773fffab50ceae6` |
| python | containers-api | `collections/__init__.py` | `tests/fixtures/m6/corpus/python/containers-api/__init__.py` | 53021 | `cb8367b8edd188662143ea2e3942d360c2deae51c72fd779ec898f5076d2c2b9` |
| python | containers-api | `dataclasses.py` | `tests/fixtures/m6/corpus/python/containers-api/dataclasses.py` | 71537 | `e8439c8b111856645a8b31e0dbbba532b494426399bad456079c0e5730ad322e` |
| python | containers-api | `functools.py` | `tests/fixtures/m6/corpus/python/containers-api/functools.py` | 43564 | `9db56d38172c4c9e689b21cc58c8538008b09d86b682faf4dd193b529cdd79d5` |
| python | containers-api | `contextlib.py` | `tests/fixtures/m6/corpus/python/containers-api/contextlib.py` | 27801 | `c1e0d67b2007de11ae93cd36cf6faf38d9ab32656a832d592a49325eec579f96` |
| python | containers-api | `pathlib/__init__.py` | `tests/fixtures/m6/corpus/python/containers-api/pathlib/__init__.py` | 46807 | `042a4d0a5e1ef66778daa86dc269af205bd42d06e793e53d8b99dff4c45928ca` |
| python | async-io | `asyncio/base_events.py` | `tests/fixtures/m6/corpus/python/async-io/base_events.py` | 81508 | `3e54aa78ed18af0ee5a93384a63fd522496d1805b56ab6561e54c4fdb0869127` |
| python | async-io | `asyncio/tasks.py` | `tests/fixtures/m6/corpus/python/async-io/tasks.py` | 40893 | `85a314ab91924a253828211127d6498061b5f232cba01aec92de6172863e1f2e` |
| python | async-io | `http/server.py` | `tests/fixtures/m6/corpus/python/async-io/server.py` | 53318 | `ace1320105a1f21b09b4c50179af8d4cdbda95cd4f82cb5f4527de4cd5ab8551` |
| python | async-io | `subprocess.py` | `tests/fixtures/m6/corpus/python/async-io/subprocess.py` | 90748 | `7fa4af83422024a19e64a80937f6c8094244c3397372a495b348dfbe44a5dd72` |
| python | async-io | `urllib/request.py` | `tests/fixtures/m6/corpus/python/async-io/request.py` | 77512 | `48fcaa1b047f09f53abf37a36184686a96d56ddaacc63ae6f9ebe9db1827f784` |
| python | parsing-config | `argparse.py` | `tests/fixtures/m6/corpus/python/parsing-config/argparse.py` | 106825 | `b9f0fa53be3d7c9c10a71a8eecc538a27c32fbe7abe337818d0d36e138bfc5c5` |
| python | parsing-config | `email/parser.py` | `tests/fixtures/m6/corpus/python/parsing-config/parser.py` | 4970 | `5af6ef2ef9eb5aed6cae264ec2418ac466fe4316b41fd3f7ece4b149d521a1ee` |
| python | parsing-config | `json/decoder.py` | `tests/fixtures/m6/corpus/python/parsing-config/decoder.py` | 12877 | `dc98d3e677612ea7311303f06a144cec6b91ebadc7ec037d1777501647578a07` |
| python | parsing-config | `re/__init__.py` | `tests/fixtures/m6/corpus/python/parsing-config/__init__.py` | 17876 | `741a9de729ed8207bfa19db990f8826f1bf3661f33d0970a80c08cd1338ebc35` |
| python | parsing-config | `configparser.py` | `tests/fixtures/m6/corpus/python/parsing-config/configparser.py` | 55828 | `503e39c7a2f2e7594791d2908fbeb2ee2546d05f97b675ab666c836714ce9215` |
| python | reflection-tools | `inspect.py` | `tests/fixtures/m6/corpus/python/reflection-tools/inspect.py` | 128180 | `f1555059ddc7e2ab15dce44429021c8ab86d1cbd8c448f2084b0d2cd3210d3c8` |
| python | reflection-tools | `typing.py` | `tests/fixtures/m6/corpus/python/reflection-tools/typing.py` | 136036 | `de569368c2c4958b7aaddbe755056860a89b1d313f69d437177864f37cb2503b` |
| python | reflection-tools | `unittest/case.py` | `tests/fixtures/m6/corpus/python/reflection-tools/case.py` | 64227 | `a79b422eec43c90352e25a54bce8cee106811974c8dea9405199e4caa689ffe9` |
| python | reflection-tools | `pprint.py` | `tests/fixtures/m6/corpus/python/reflection-tools/pprint.py` | 24412 | `0b807d4a62c4292ead5b64e1b455f98b0ba225667ff3ee74bd7e0b873620402d` |
| python | reflection-tools | `zipfile/__init__.py` | `tests/fixtures/m6/corpus/python/reflection-tools/__init__.py` | 94478 | `8d2cf869f773f3c80fdfe79bc6e411b42a2fdba9bccd51a9a45d02c72078514a` |
| go | data-encoding | `archive/tar/common.go` | `tests/fixtures/m6/corpus/go/data-encoding/common.go` | 25137 | `4cd57ac0332097a3fa3af963e3a6a33beba52a4b82929c533d181a0c6cf055dc` |
| go | data-encoding | `bytes/bytes.go` | `tests/fixtures/m6/corpus/go/data-encoding/bytes.go` | 37592 | `e0695206833688b57e9d26014dcd28e3379fc09aafb4c702a82b90563cc11b23` |
| go | data-encoding | `compress/gzip/gunzip.go` | `tests/fixtures/m6/corpus/go/data-encoding/gunzip.go` | 8663 | `5886344b7fd61358d430872ab735653b16a314c87dab1f0bde4d8d9db0381ec4` |
| go | data-encoding | `encoding/json/decode.go` | `tests/fixtures/m6/corpus/go/data-encoding/decode.go` | 36122 | `1632161a34c8286722716a48ba0b5e0c3d117a2e017e79ace676403808a16e6e` |
| go | data-encoding | `net/url/url.go` | `tests/fixtures/m6/corpus/go/data-encoding/url.go` | 38458 | `44c33f88526abf3b5955d6c97297be5c9d228e741b33e52c940dcac5a496e091` |
| go | io-filesystem | `bufio/bufio.go` | `tests/fixtures/m6/corpus/go/io-filesystem/bufio.go` | 22506 | `01cda8edce0b23c41fc64bb20a28c8a13cbd0a44f8535fe10555e6ba65711676` |
| go | io-filesystem | `io/io.go` | `tests/fixtures/m6/corpus/go/io-filesystem/io.go` | 23003 | `3945d328a9072e4f5970b7d4bc0eb834eec29fd22889a1ed9f3fb76ad41c3274` |
| go | io-filesystem | `io/fs/fs.go` | `tests/fixtures/m6/corpus/go/io-filesystem/fs.go` | 10074 | `f1982b5825f05c3b4824b5a111f351e20c9974392554f6ab0a63f8a906cb094b` |
| go | io-filesystem | `os/file.go` | `tests/fixtures/m6/corpus/go/io-filesystem/file.go` | 30343 | `d77653afbcbec5256b56aee25dce3df3ed001f964c9b245b848a5d378884bcb3` |
| go | io-filesystem | `path/filepath/path.go` | `tests/fixtures/m6/corpus/go/io-filesystem/path.go` | 16060 | `4c293f799c5b0ca60d54b747881f439dc6bec7caff4fa8d2a9569ba9be720b4e` |
| go | control-text | `errors/errors.go` | `tests/fixtures/m6/corpus/go/control-text/errors.go` | 3091 | `865b9cce008bf68d4d2cc4146455a9c5692756bbe57be29ee1ef0de345dafe1e` |
| go | control-text | `flag/flag.go` | `tests/fixtures/m6/corpus/go/control-text/flag.go` | 40845 | `eb3238110346601e8e014dac5e5fa873bde7c94bb2f33053f92fd175c1b2a1f1` |
| go | control-text | `fmt/print.go` | `tests/fixtures/m6/corpus/go/control-text/print.go` | 33315 | `10d7cd625d83a15f70b6e61641d3cebd4e4d49d7e0f2a24d5d2b59988074d2f7` |
| go | control-text | `log/log.go` | `tests/fixtures/m6/corpus/go/control-text/log.go` | 13840 | `57ac96bed54d29c3ed472f6af3001a6258021d123363068d3630875b7704ecf0` |
| go | control-text | `regexp/regexp.go` | `tests/fixtures/m6/corpus/go/control-text/regexp.go` | 41551 | `a3e6d904aba2f2e5e4fb8fbbdbe817b317f9ce4bd1e1f1edfe4bcb0b0c552fcc` |
| go | runtime-server-testing | `net/http/server.go` | `tests/fixtures/m6/corpus/go/runtime-server-testing/server.go` | 140485 | `10c0a1fa7cc5224c949f57b7054e025bede1a6d0662fef90473d799ee95e405b` |
| go | runtime-server-testing | `runtime/runtime.go` | `tests/fixtures/m6/corpus/go/runtime-server-testing/runtime.go` | 10002 | `fe478d164989b5cd5783c9820d99879623780ba353f836f499238e76efb24fd8` |
| go | runtime-server-testing | `sync/once.go` | `tests/fixtures/m6/corpus/go/runtime-server-testing/once.go` | 2525 | `3bc00bab32acd134ddf50c87fdbd1dd70502f224b7684a801a077dfe0a05eb3f` |
| go | runtime-server-testing | `testing/testing.go` | `tests/fixtures/m6/corpus/go/runtime-server-testing/testing.go` | 94240 | `27c59df1832eae458ab8d2d4b6a6252bbd1ea2a3001734910d1ce2decff16f81` |
| go | runtime-server-testing | `text/template/exec.go` | `tests/fixtures/m6/corpus/go/runtime-server-testing/exec.go` | 34130 | `ca14feb551ec536deeddfd46efdfa60d1c328e6d1b00cd5aa6ca944e379c282a` |

This corpus is an audit fixture set, not a random sample and not comprehensive language coverage. The 20 files per language were stratified before parser outputs were examined. No source file may be substituted after the baseline/candidate sweep starts.
