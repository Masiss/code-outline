# Review độc lập về hợp nhất L1–L4 và hướng tới Core 0.1

Ngày 30/12/2026 · Nhánh `research/system-wide-core` · Source tại `45ae057dfb7ea6e2512dfb15c11c8a17c700f2ca`

**Core đã giảm được công việc lặp ở L1 → L2. Từ L2 tới L4, kết quả vẫn có thể thay đổi theo thứ tự gọi API, đường cập nhật và trạng thái cache.** Ưu tiên có tác động lớn nhất là để runtime quyết định một lần cách tạo declarations cho mỗi revision, rồi thống nhất điều kiện tái sử dụng ở các consumer.

Bằng chứng rõ nhất là phép đổi Python `x = 1` thành `x = 2`. Core trực tiếp giữ được declaration `x` sau edit. Pi helper làm mất `x` dù báo `Complete`. Mở mới cùng nội dung lại thấy `x`. Muốn đánh giá consolidation, cần theo dữ liệu tới kết quả mà client nhận được.

Đây là nhận định tại một snapshot. Mục tiêu và gate thuộc [PRODUCT](../../PRODUCT.md#L299), hành vi thuộc [DESIGN](../../DESIGN.md#L62), các invariant T1–T10 thuộc [ARCHITECTURE](../../ARCHITECTURE.md#L274), quy trình thuộc [AGENTS](../../AGENTS.md#L123). Mức ưu tiên bên dưới là đề xuất của người review.

## 1. Đối chiếu trước và sau consolidation

Mốc đối chứng `3e1c815` đã có shared structural parser cho lambda và closure. Các thay đổi sau đó tác động tới những phần khác nhau của đường thực thi.

| Thay đổi | Giá trị đã xác định | Giới hạn còn lại |
|---|---|---|
| `53b5a86`, `72e82f1`, `3e1c815` | Dùng chung cách nhận diện postfix, cast, generic arguments, lambda và closure ở nhóm frontend dùng dấu ngoặc nhọn | L3 vẫn nhận diện nhiều cấu trúc từ token |
| `d22942b` | Đọc facts lần đầu không còn lấy mất state cần cho lần edit sau | Helper có thể chọn outline khác trước khi gọi runtime |
| `9fa5b4a` | Borrow facts của summary, hỗ trợ lowering từ full tree và truyền uncertainty vào relationship extraction | Vẫn tạo vector declarations mới, một số consumer chỉ xét diagnostics |
| `55b8ec1` | Tính cả dung lượng retained facts trong runtime stats | Chưa tính vector trong outline cache |
| `668c9f4`, `45ae057` | Sửa generic arrow và mở rộng TypeScript decorated/ambient declarations, thêm uncertainty cho workspace | Incremental workspace chưa cập nhật đầy đủ uncertainty |

**Đã tái hiện qua runtime.** Với `diagnostics_only` và `open_shared_with_declaration_lowering`, dùng cùng chuỗi open → lower → edit → lower.

| Edit | `3e1c815` sau edit | `45ae057` sau edit | Mở mới source cuối |
|---|---|---|---|
| Python `x = 1` → `x = 2` | Không lấy được artifact | `x` | `x` |
| JS `function f(){}` → `function g(){}` | Không lấy được artifact | `g` | `g` |

[Borrow facts](../../src/engine/session/diagnostic/lex_open.rs#L21), [merge và finalize khi edit](../../src/engine/session/diagnostic.rs#L371) và [runtime lowering](../../src/application/runtime/backend.rs#L290) giải thích cải thiện này. [Regression hiện có](../../tests/application_research_regressions.rs#L1313) cũng đi theo thứ tự lower trước edit.

**Đối chứng bổ sung.** Trong các ca nhỏ đã thử, Go đổi tên receiver type đặt trước hoặc sau method, C# đổi file-scoped namespace, JS và Python đổi documentation đều cho tên, parent và documentation sau edit khớp fresh. Với TypeScript, cả full và summary ở `45ae057` lấy được `User → order`, `"pkg" → Options → port` và `Window → custom` ở ba mẫu decorated/ambient mà `668c9f4` trả về `None`. Đây là bằng chứng cục bộ cho tiến bộ ở L2.

## 2. Các lỗi đã tái hiện

### P0 · Vue có thể panic khi relationship scanner gặp UTF-8

Input hợp lệ `<template><div>xé</div></template>` được Core đọc với status `Complete`. Gọi `relationship_snapshot` sau đó gây panic tại [lexical/token/mod.rs:354](../../src/application/relationship/lexical/token/mod.rs#L354). Với `<div>xa</div>` thì thành công, đổi thành `<div>xé</div>` tái hiện lỗi. Scanner cắt chuỗi theo bảy byte để so sánh với `<script`, có thể dừng giữa một ký tự. Vòng tìm thẻ đóng cũng [cắt theo độ dài cố định](../../src/application/relationship/lexical/token/mod.rs#L392).

Một lỗi khác xuất phát từ việc nhận diện region hai lần. Với `<script lang="coffee">foo()</script>` ở Vue, relationship analyzer tạo usage `foo` và báo `parse_uncertain = false`. Với script `coffee` chứa `export const x = 1;`, cả Vue và Svelte trả artifact rỗng, coverage sạch. [Core đã nhận ra dialect không hỗ trợ](../../src/engine/frontends/component/parser.rs#L237), nhưng [lowering trả danh sách rỗng](../../src/engine/frontends/component/declarations.rs#L69) và [application tự chọn JS hoặc TS](../../src/application/relationship/lexical/token/mod.rs#L315).

**Đề xuất.** Sửa ngay cả hai phép cắt UTF-8. Dùng chung region descriptors và dialect routing giữa Core, lowering và lexical extraction. Mang trạng thái unsupported của region tới consumer. Tách độ hoàn chỉnh của host document khỏi coverage của script nhúng.

### P1 · Thứ tự gọi API quyết định kết quả L2

Mở Python `x = 1` trên hai runtime diagnostics-only có thu thập facts. Cùng source, revision và cấu hình.

| Lần đọc đầu | Artifact khi gọi `lower_outline_artifact()` | Uncertain |
|---|---:|---|
| `lower_outline_artifact()` | 1 declaration | false |
| `declarations()` | 0 declaration | true |

[declarations](../../src/application/runtime.rs#L341) gọi [declaration_artifact](../../src/application/runtime/backend.rs#L342), chỉ thử facts của backend full Core trước khi fallback legacy. [lower_outline_artifact](../../src/application/runtime/backend.rs#L290) hỗ trợ cả CoreDiagnostics nhưng trả cache trước. Lần đọc đầu tiên có thể lưu kết quả khác vào cache dùng chung. JS và TS trong probe vẫn giữ số declaration nhưng thay đổi cờ uncertainty.

**Đề xuất.** Để cả hai API dùng chung logic lấy artifact. Kiểm tra revision, khả năng lowering và fallback tại cùng một nơi.

### P1 · Edit qua helper vẫn bỏ qua Core facts

Qua protocol `context` của Pi helper, mở `a.py` chứa `x = 1`, ghi lại file thành `x = 2`, gọi lại `context` trong cùng process.

| Tình huống | Revision | Declarations | Focus | Status |
|---|---:|---:|---|---|
| Mở ban đầu | 1 | 1 | x | Complete |
| Sau edit | 2 | 0 | Trống | Complete |
| Process mới mở source cuối | 1 | 1 | x | Complete |

Lỗi đã có ở `3e1c815` và còn ở `45ae057`. Chế độ `--scale` cũng tái hiện trên `668c9f4`. Đổi tên thành `xx` thay vì đổi số cũng làm mất declaration khi edit.

[optional_parse_for_refresh](../../integrations/pi-helper/src/service.rs#L849) thử workspace cache, incremental outline và legacy parse trước khi cập nhật active document. [update_document](../../integrations/pi-helper/src/service.rs#L1231) chỉ tìm Core artifact mới khi chưa nhận sẵn parsed result. Ngoài ra, [đường mở JS/TS lớn](../../integrations/pi-helper/src/service.rs#L955) có thể dựng relationship từ legacy song song với Core. Cần kiểm tra hai consumer có dùng cùng semantics trước khi giữ tối ưu này.

**Đề xuất.** Runtime sở hữu quyết định producer cho active revision. Helper chia sẻ kết quả đó với structural delta, workspace và relationship. Đo lại toàn bộ `context` và edit, bao gồm công việc trước `update_document`.

### P1 · Compact index bỏ sót thay đổi import

Đổi duy nhất module đích từ `'./a'` thành `'./b'` trong đoạn sau.

```javascript
import { f } from './a';
f();
```

| Đường chạy | Số thay đổi |
|---|---:|
| Fresh `relationship_delta` | 2 ImportChanged |
| `RelationshipWorkspace` | 2 ImportChanged |
| `RelationshipIndex` | 0, coverage_uncertain = false |

Kết quả như nhau ở workspace một và hai file. Hai thay đổi tương ứng với bỏ import cũ và thêm import mới. [Nhánh compact](../../src/application/relationship/index.rs#L345) bỏ qua delta khi declarations giống nhau. [So sánh đầy đủ](../../src/application/relationship/delta.rs#L56) xét cả imports và exports.

**Đề xuất.** Chỉ bỏ qua delta khi những thành phần mà consumer phụ thuộc đều không đổi. Dùng đường tính đầy đủ khi chưa chứng minh được điều kiện này.

### P1 · Coverage bị mất qua cache và incremental updates

Probe chủ động đặt `coverage_uncertain = true` trên một artifact hợp lệ có diagnostics rỗng để kiểm tra riêng việc truyền metadata. Đây là phép thử consumer với cờ được cung cấp tường minh.

| Thao tác | Kết quả quan sát |
|---|---|
| Fresh relationship snapshot | true |
| RelationshipWorkspace nhận artifact mới cho cùng source sau bản clean | false |
| Structural delta từ clean sang uncertain | false |
| Lazy workspace full upsert sau đổi thân hàm Rust | 1 uncertain file, candidate true |
| Lazy workspace incremental cùng edit | 0 uncertain file, candidate false |
| Lazy workspace incremental rename `alpha` → `bravo` | 0 uncertain file, candidate false |

[Structural delta](../../src/application/feedback/structural.rs#L214) chỉ đọc diagnostics. [Relationship cache](../../src/application/relationship/workspace.rs#L375) chấp nhận cùng source identity. [Advance identity](../../src/application/workspace/lazy/update.rs#L151) giữ metadata cũ và [rename](../../src/application/workspace/lazy/rename.rs#L227) sao chép uncertainty từ file trước. [Regression mới](../../tests/application_workspace_lazy.rs#L588) thử full upsert.

**Đề xuất.** Dùng chung predicate uncertainty và cập nhật metadata khi publish mọi revision, kể cả khi không cần dựng lại postings. Phân biệt coverage của registered inputs với coverage phân tích của từng file.

### P1 · Lazy lookup phụ thuộc việc artifact còn trong cache

Đăng ký Core artifact của Python `x = 1` vào `SourceBackedWorkspaceIndex`, finalize và lookup `x`. Khi chưa seed cache, kết quả có 0 candidate. Sau `seed_parsed_verified` với chính artifact đã đăng ký, kết quả có 1 candidate. Cả hai lần đều báo `complete_for_registered_inputs = true`.

[load_file](../../src/application/workspace/lazy.rs#L396) gọi legacy parse khi cache miss. Tên đã được index theo Core có thể biến mất khi dựng lại candidate. Probe kiểm tra cache lạnh và đã seed, chưa ép eviction bằng tải 50k file.

**Đề xuất.** Lưu đủ thông tin để dựng lại đúng loại artifact, hoặc giữ dữ liệu tối thiểu đủ trả candidate. Đo chi phí hai phương án với cùng tập kết quả.

### P2 · L3 nhầm phạm vi của JavaScript var

```javascript
function f() {
    { var x = foo; }
    return x();
}
```

`x()` bị ghi là `Unresolved`. Khi file khác đổi exported function `x` thành `y`, workspace báo file trên là ứng viên chịu ảnh hưởng. Đưa `var x` ra khỏi block bên trong thì candidate biến mất. Với `let` và `const`, binding trong block thực sự kết thúc ở dấu đóng block.

[Analyzer](../../src/application/relationship/lexical/analyzer/mod.rs#L277) xử lý chung ba keyword và [binding storage](../../src/application/relationship/lexical/analyzer/bindings.rs#L76) dùng brace scope hiện tại. Đây là false candidate, chưa phải false-confirmed resolution. Quy tắc chọn function scope hay block scope nên thuộc frontend JS/TS.

## 3. Complexity và chi phí tính toán

Ba nguồn complexity còn lại có cùng đặc điểm. Một quyết định có thể được đưa ra ở nhiều nơi với lượng thông tin khác nhau.

1. **Chọn producer.** Core lowering, legacy parser và incremental outline đều tạo `ParseResult`. Cùng source identity chưa bảo đảm cùng tập declarations, parent hay coverage.
2. **Chọn điều kiện reuse.** Runtime, eager/lazy workspace và full/compact relationship tự quyết định phần nào có thể bỏ qua. Đổi import và đổi uncertainty đều có thể giữ nguyên declarations.
3. **Diễn giải syntax.** Frontend đã biết region, scope và declaration. Một số consumer quét source hoặc tokens để suy luận lại. Lỗi Vue và `var` cho thấy hậu quả.

### Công việc đã giảm và phần còn lại

| Cơ chế | Lợi ích | Chi phí cần theo dõi |
|---|---|---|
| Shared `Arc<str>`, `Arc<ParseResult>` và borrowed facts | Giảm copy source và clone facts | [outline_from_facts](../../src/application/runtime/backend.rs#L357) vẫn tạo vector riêng |
| Reuse item trong summary | Giảm số item phải parse | [merge_edit_declaration_facts](../../src/engine/session/diagnostic/summary.rs#L312) duyệt counts, copy prefix, dịch spans và parent ở suffix. Edit nhỏ vẫn có thể tốn công tuyến tính theo tổng số facts |
| Borrowed token view và compact sink | Giảm token vector và usage materialization trên đường đủ điều kiện | [Full extraction](../../src/application/relationship/extract.rs#L31) vẫn tokenize. [Helper edit](../../integrations/pi-helper/src/service.rs#L1276) truyền `None` cho runtime tokens |
| Diagnostic summary | Không giữ full tree cho mọi document | [Mỗi query trên summary](../../src/engine/session/diagnostic.rs#L503) tạo session tạm. Hợp lý với query hiếm |
| Structural parser dùng chung | Nhiều frontend dùng cùng thuật toán statement và expression | [Post-pass](../../src/engine/frontends/shared/structural.rs#L439) flatten tokens, tạo syntax index, AST tạm rồi materialize green nodes |
| Mixed-language lowering | Tái sử dụng JS/TS declaration rules | [Component lowering](../../src/engine/frontends/component/declarations.rs#L38) parse lại script payload nếu chưa dùng chung embedded result |

### Hai phép đo cần đọc đúng phạm vi

**Probe trực tiếp tại `668c9f4`.** Với 1.000 Python assignments, runtime báo 53.248 B retained facts. `estimated_retained_bytes` giữ nguyên 140.968 B trước và sau lowering. Vector declarations vừa tạo có dung lượng 56.000 B theo `capacity × size_of`. [RuntimeStats](../../src/application/runtime/stats.rs#L6) cộng facts nhưng chưa cộng vector trong outline cache. Đây là logical allocation, chưa đo process HWM. Khi bổ sung accounting cần tránh đếm lặp các allocation được chia sẻ.

**Số liệu lịch sử.** [Strategy record](CORE-0.1-DEVELOPMENT-STRATEGY-20261229.md#L194) ghi 66 file JS/TS/Python, đường edit cũ 79.695 µs và mới 41.767 µs, 0 fallback, 2 mismatch trên 86 legacy TS declarations. Đã đối chiếu hash của `.cache/wave8/vertical-probe.json`. Trường `per_lang` dùng tuple nên receipt chưa phải JSON hợp lệ. Tỷ lệ khoảng 1,9 lần chỉ mô tả đường được đo. Nó chưa chứng minh mức tăng tốc end-to-end của helper, p95, churn hoặc parity hai chiều.

## 4. Bản đồ đọc source cho owner

Bắt đầu từ một edit nhỏ rồi lần ngược từ output về producer. Mỗi nhánh bên dưới có một câu hỏi cần trả lời trước khi chuyển sang nhánh tiếp theo.

```text
Source + language + revision
  ├─ Core frontend → lossless tokens → full tree hoặc diagnostic summary
  │                                      └─ DeclarationFact[]
  └─ Legacy outline ───────────────────────────────┐
                              ↓                    ↓
                         ParseResult / cached artifact
                           ├─ Structural delta
                           ├─ WorkspaceIndex / SourceBackedWorkspaceIndex
                           └─ Relationship extraction ← source hoặc runtime tokens
                                └─ lexical analyzer → usage resolver
                                     ├─ full snapshot → delta → impact
                                     └─ compact active snapshot / name index
```

### Năm đường thực thi quan trọng

| Đường chạy | Thứ tự đọc | Câu hỏi trọng tâm |
|---|---|---|
| A. Fresh parse | [Engine::parse](../../src/engine/mod.rs#L102) → [registry](../../src/engine/registry.rs#L21) → [frontend API](../../src/engine/frontend/frontend_api.rs#L35) → [document driver](../../src/engine/document.rs#L21) → [CoreTree](../../src/engine/tree/mod.rs#L412) | Ai chọn plan, kiểm tra losslessness và quyết định fallback? |
| B. Edit có full tree | [apply_edit_inner](../../src/engine/session.rs#L287) → [lexer và reuse hooks](../../src/engine/frontend.rs#L170) → [snapshot](../../src/engine/session.rs#L269) | Trạng thái lexer và parser nào cho phép giữ suffix hoặc subtree? Khi nào cần fresh parse? |
| C. Diagnostics và L2 | [open_backend](../../src/application/runtime/backend.rs#L65) → [clean_item](../../src/engine/session/diagnostic/summary.rs#L59) → [DeclarationLowering](../../src/engine/facts.rs#L32) → [merge facts](../../src/engine/session/diagnostic/summary.rs#L312) → [artifact](../../src/application/runtime/backend.rs#L290) | Ai sở hữu facts qua read, edit, recovery và cache miss? |
| D. L3/L4 | [extract](../../src/application/relationship/extract.rs#L31) → [analyzer](../../src/application/relationship/lexical/analyzer/mod.rs#L158) → [usage resolver](../../src/application/relationship/extract/usages.rs) → [delta](../../src/application/relationship/delta.rs#L226) → [compact index](../../src/application/relationship/index.rs#L219) | Thông tin nào bị loại khi chuyển từ full sang compact? Consumer còn đủ bằng chứng cho quyết định của mình không? |
| E. Live edit | [context](../../integrations/pi-helper/src/service.rs#L408) → [optional_parse_for_refresh](../../integrations/pi-helper/src/service.rs#L849) → [update_document](../../integrations/pi-helper/src/service.rs#L941) → [runtime edit](../../src/application/runtime.rs#L137) → [workspace lookup](../../src/application/workspace/lazy/lookup.rs#L157) | Producer nào thực sự chạy? Output có giống mở mới, cache lạnh và cache nóng không? |

### Cấu trúc dữ liệu và thuật toán

| Nhóm | Nơi đọc | Điều cần nắm |
|---|---|---|
| Source, offsets và revisions | [Edit](../../src/engine/source.rs), [SourceIdentity / VerifiedSource](../../src/application/source_identity.rs), [SourceBoundOutline](../../src/application/types.rs#L19) | Byte boundaries, source binding, observed revision và successful analysis revision |
| Tokens và tree | [Frontend](../../src/engine/frontend.rs#L63), [GreenToken, GreenChild, GreenNode](../../src/engine/tree/mod.rs#L158) | Lossless token inventory, trivia, width, flags, offsets suy ra qua traversal, structural sharing |
| Plan và accounting | [ParseRequest](../../src/engine/mod.rs#L61), [budget](../../src/engine/budget.rs) | WorkCounters, cancellation, limits, phân biệt logical work và physical memory |
| Generated parsing | [generated document](../../src/engine/document/generated.rs#L71), [CoreTree parser](../../src/engine/grammar/semantics/coretree_parser.rs#L151), [recovery](../../src/engine/grammar/semantics/coretree_recovery.rs#L58) | LR/GLR, semantic construction, checkpoint, prefix salvage và canonical fallback |
| Structural queries | [Pattern và Capture](../../src/engine/query.rs#L92), [syntax facts](../../src/engine/facts.rs#L292), [projection](../../src/engine/projection.rs#L83) | Field matching, source order, retained structure và opaque regions |
| Incremental state | [IncrementalSession](../../src/engine/session.rs#L84), [SummaryState](../../src/engine/session/diagnostic/summary.rs) | Full tree hoặc token ranges theo item, lexer convergence và kiểm tra trước commit |
| L2 | [DeclarationFact](../../src/engine/facts.rs#L22), [outline](../../src/outline.rs) | Name, range, signature, documentation và parent. Parent là index trong tập facts, cần hiệu chỉnh khi merge |
| Structural workspace | [WorkspaceIndex](../../src/application/workspace/index.rs), [lazy index](../../src/application/workspace/lazy.rs), [lookup](../../src/application/workspace/index/query.rs#L97) | Inverted name index, compact symbols, front-coded names, candidate rematerialization |
| Relationships | [types](../../src/application/relationship/types.rs), [ActiveSnapshot](../../src/application/relationship/active_snapshot.rs), [workspace](../../src/application/relationship/workspace.rs), [interface fingerprint](../../src/application/relationship/summary.rs#L218) | Bindings, usages, evidence, full snapshots, compact membership và invalidation theo dependency |

### Frontend và build profile

[Public API](../../src/lib.rs#L53) vẫn có legacy outline. Với `application`, JS/TS/Python dùng Core mặc định. Tám ngôn ngữ còn lại dùng `OutlineOnly` nếu thiếu `grammar-dev`. Khi bật cả hai feature, runtime có đường Core cho cả 11 ngôn ngữ. [Routing canonical](../../ARCHITECTURE.md#L117) phân biệt routing với mức qualification.

| Nhóm | Nơi đọc | Biên trách nhiệm |
|---|---|---|
| JS/TS và Python | [JS/TS declarations](../../src/engine/frontends/javascript/declarations.rs), [Python declarations](../../src/engine/frontends/python/declarations.rs) | Procedural parsing, binding targets, declaration kinds và documentation |
| C, C++, Java, C# | [SimpleGeneratedLanguage](../../src/engine/frontends/shared/simple_generated.rs#L35), [decl_tokens](../../src/engine/frontends/shared/decl_tokens.rs), [structural](../../src/engine/frontends/shared/structural.rs#L255) | Generated parser, token-header lowering, language-owned roles, shared statement/expression parser |
| Rust và Go | [SchemaDeclarationLowering](../../src/engine/frontends/shared/decl_lowering.rs#L76), [Go receiver](../../src/engine/frontends/go/declarations.rs#L100) | Schema fields, member facts, cross-item finalization |
| Vue và Svelte | [component parser](../../src/engine/frontends/component/parser.rs#L134), [mixed](../../src/engine/mixed.rs#L72), [script lowering](../../src/engine/frontends/component/declarations.rs#L38) | Host regions, dialect, embedded parse, mapping về source gốc |

## 5. Thứ tự phát triển đề xuất tới Core 0.1

| Ưu tiên | Thay đổi | Cách kiểm tra trong suite hiện có |
|---|---|---|
| 1 | Sửa UTF-8 panic và truyền unsupported region tới consumer | Host có Unicode, script hỗ trợ và script không hỗ trợ |
| 2 | Hợp nhất logic chọn artifact ở runtime. Helper và lazy workspace dùng cùng semantics | Đảo thứ tự đọc, so fresh với edit, cache lạnh với đã seed, full với summary |
| 3 | Tính khác biệt ở cấp file cho declarations, imports/exports, bindings, usages, ranges và coverage theo nhu cầu từng consumer | So full với compact khi chỉ đổi import, chỉ đổi coverage, đổi thân hàm và rename |
| 4 | Chuyển quy tắc scope, binding và dialect về frontend. Giữ traversal, storage và delta dùng chung | Thử JS/TS, Python, một generated frontend và một mixed frontend, sau đó mở rộng đủ 11 |
| 5 | Đo lại chi phí theo đường chạy thực, cùng capability và output | Đếm parse, tokenize, materialization, hit/miss, work, p95, HWM và churn. So cả đường thành công lẫn fallback |
| 6 | Khép các khoảng trống ngôn ngữ, package loader và qualification hiện có | Giữ nguyên [gate Core 0.1](../../PRODUCT.md#L299) và tính độc lập của formal reserve |

Nên giữ immutable tree, selective execution, frontend-owned semantics, file-level summaries và khả năng chọn parser theo thực nghiệm. Chưa có bằng chứng cần viết lại grammar engine hay xây một hệ thống dependency tracking toàn cục. Với mỗi phần mở rộng structural grammar, nên xác định query, recovery hoặc consumer nào được cải thiện và phép quét nào có thể bỏ.

**Đánh giá tại snapshot này là PARTIAL / OPEN.** L1 đã có nền tảng dùng chung đáng giữ. L2 tiến bộ rõ khi đọc trực tiếp từ Core. L3/L4 còn thiếu nhất quán giữa execution paths. Các [kết quả phát triển và phần còn mở](CORE-0.1-DEVELOPMENT-STRATEGY-20261229.md#L296) chưa đủ để kết luận đạt gate. Helper được dùng để kiểm tra tích hợp dọc, Pi không thuộc release gate 0.1.

### Phạm vi kiểm chứng

Review dựa trên diff và source, các bản build offline tách biệt cùng probe nhỏ qua Rust API và Pi helper protocol. Library probe dùng `application,grammar-dev`, helper bật `grammar-dev`. Source ban đầu ở `668c9f4` cùng thay đổi đang làm đã được đối chiếu lại với `45ae057`. Các ca cụ thể ở trên phân biệt kết quả thực thi, nhận định từ source và số liệu đã ghi trước đó. Harness tạm đã được dọn. Không chạy full feature matrix, `tools/check.sh`, exhaustive qualification, benchmark chính thức hoặc formal reserve cho review này.

**Với cùng source, revision và capability, người dùng phải nhận được cùng kết quả** bất kể thứ tự truy vấn, lịch sử edit, cache residency hay cách lưu dữ liệu.
