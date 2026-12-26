# Code-outline — Product Specification

**Trạng thái:** Đặc tả sản phẩm tổng hợp từ 22 quyết định PRODUCT-01–22, đã được owner thống nhất; nguồn chính thức về mục tiêu, phạm vi, capabilities và product gates. Gap audit 0.1 hiện tại: [docs/PRODUCT-0.1-GAP-MATRIX.md](docs/PRODUCT-0.1-GAP-MATRIX.md).

## 0. Vai trò của tài liệu

`PRODUCT.md` là nguồn chính thức về mục tiêu, đối tượng sử dụng, phạm vi, hành vi cấp sản phẩm và quality gates. Nó không quy định implementation.

- `DESIGN.md` sở hữu interaction, input/output contracts, interfaces và trải nghiệm cụ thể.
- `ARCHITECTURE.md` sở hữu module, ownership, data flow, dependency boundaries và các quyết định kỹ thuật.
- `AGENTS.md` sở hữu quy tắc thực thi, lệnh kiểm thử và điều hướng tài liệu.
- Owner chốt product goals, acceptance targets, phạm vi và giới hạn; research/implementation direction do evidence và problem-driven inquiry dẫn dắt, không bị giới hạn bởi checklist hoặc cấu trúc milestone cố định. Evidence, experiments và report là hồ sơ chứng minh, không phải nguồn chỉ dẫn song song.

Một yêu cầu chỉ có một nơi định nghĩa. Nếu có mâu thuẫn, phải làm rõ với owner; không âm thầm hạ gate, bỏ contract hoặc chọn tài liệu thuận tiện hơn. Tài liệu này không thay đổi trạng thái qualification lịch sử, không mặc định công nhận implementation hiện tại là qualified và không tự mở milestone mới.

**Quy ước:** Mandatory là điều kiện bắt buộc trong phạm vi release/capability áp dụng. Stretch là đích nâng cao, không thay thế mandatory. Pending là chưa cam kết triển khai. Các ngưỡng đánh dấu **Proposed** chưa được owner xác nhận riêng; không được dùng làm release gate bắt buộc hoặc tự xem như đã đạt.

## 1. Sản phẩm và người dùng

Code-outline là một framework phân tích code **nhẹ, hiệu năng cao, có thể mở rộng, native-first, độc lập, đa ngôn ngữ, local-first và incremental**, cung cấp parsing, structural intelligence và language intelligence cho developer tools, editors và coding agents. Triết lý xuyên suốt là **minimal machinery, maximal useful capability**.

Mục tiêu là xây một parser có thể vượt Tree-sitter, đồng thời cung cấp intelligence đáng tin cậy để người dùng hiểu code, điều hướng code và giúp agent viết code ít lỗi hơn. Chất lượng, khả năng sử dụng và chi phí tài nguyên đều là thuộc tính sản phẩm, không phải việc làm sau cùng.

| Sản phẩm / người dùng | Nhu cầu và giá trị đích |
|---|---|
| Standalone parser / CLI — developer, tooling | Parse code, truy vấn cấu trúc, nhận diagnostics và cập nhật incremental; sử dụng độc lập với workspace intelligence. |
| Framework / SDK — người xây developer tools | Tích hợp các capability cần thiết, mở rộng ngôn ngữ và tái sử dụng cùng nền tảng intelligence. |
| Pi extension — coding agent và người dùng Pi | Chủ động nhận thông tin hữu ích về thay đổi, lỗi và vị trí bị ảnh hưởng; giảm lỗi còn sót lại mà không làm nhiễu workflow. |
| Neovim plugin — người dùng editor | Syntax và structural intelligence (highlighting, folding, indentation, text objects, selection), navigation, symbols, references và diagnostics trong phạm vi được qualified. |
| Language / query package authors | Phát triển, kiểm thử, phân phối packages mà không phải fork hoặc sửa generic core cho mọi ngôn ngữ. |

Core là nền tảng chung. Pi là application ưu tiên sau khi core đủ vững; Neovim triển khai sau. Các ứng dụng không phải tự xây lại analysis engine riêng.

## 2. Phạm vi intelligence và ngôn ngữ

### 2.1. Chiều sâu capability (PRODUCT-04)

| Level | Capability | Output đích | Cam kết |
|---|---|---|---|
| L1 | Parsing | Lossless syntax tree, tokens, source ranges, diagnostics, error recovery, changed ranges, incremental snapshots, mixed-language regions | Bắt buộc |
| L2 | Structural intelligence | Declarations, signatures, containers, fields, outline, structural queries và captures | Bắt buộc |
| L3 | Lexical intelligence | Scopes, bindings, symbol identities, lexical references, shadowing, definition/lookup có evidence | Bắt buộc |
| L4 | Relationship intelligence | Import/export, qualified references, usages, call relationships, cross-file relationships và change impact có evidence | Bắt buộc |
| L5a | Bounded semantic intelligence | Kiểm tra contracts, arity, types, flow, member/heritage hoặc các lỗi và repair suggestions có thể xác minh trong phạm vi rõ ràng | Có điều kiện: chỉ hỗ trợ chính thức sau qualification độc lập |
| L5b | Compiler-grade semantics | Full type inference, generic/trait/overload resolution, macro expansion, compiler-grade flow và các semantics chuyên sâu tương ứng | Pending; phát triển sau, chưa cam kết LSP parity |

Ưu tiên hoàn thiện L1–L4 trước. L3–L4 cũng phải nêu rõ giới hạn resolution; dynamic dispatch, macro hoặc những trường hợp đòi hỏi semantics chưa có không được suy đoán thành kết luận. L5a không phải một danh sách bắt buộc phải triển khai hết. Những capability đã có nhưng chưa đạt tiêu chuẩn rộng chỉ ở trạng thái phù hợp với evidence của chúng.

Không cạnh tranh language server chuyên biệt bằng những tính năng thiếu chắc chắn. Nếu sau này theo đuổi L5b hoặc LSP parity thì phải đủ nền tảng để đạt chất lượng tương đương trong phạm vi cam kết. LSP protocol không phải thước đo độ sâu semantic. Code-outline không phụ thuộc vào LSP, Pi Lens hoặc zg để thực hiện các capability của mình.

### 2.2. Language support (PRODUCT-03, PRODUCT-20)

Phạm vi phát triển hiện tại gồm **11 ngôn ngữ**: JavaScript, TypeScript, Python, Go, Rust, C, C++, Java, C#, Vue, Svelte. Hoàn thiện đồng đều cả 11 trước khi mở rộng tiếp; đây không phải giới hạn sản phẩm dài hạn.

Mô hình hỗ trợ là **nền tảng chung + chiều sâu riêng**. Mọi ngôn ngữ chính thức phải đạt các capability contracts và mandatory gates L1–L4 tương ứng; các đặc thù được qualified theo ngôn ngữ. Không bắt buộc một ngôn ngữ phải có mọi L5a check của ngôn ngữ khác. Có frontend không đồng nghĩa đã hỗ trợ đầy đủ.

Hướng tới v1.0 hỗ trợ toàn bộ hoặc phần lớn các ngôn ngữ lập trình phổ biến. Danh sách và định nghĩa độ bao phủ dài hạn chưa chốt; không tự đặt một con số ngôn ngữ làm đại diện cho mục tiêu này.

Mở rộng theo batch có chọn lọc, kết hợp nhu cầu thực tế, độ phổ biến, sự đa dạng grammar/paradigm, áp lực tiến hóa core và khả năng tái sử dụng. Không đặt trước số ngôn ngữ mỗi batch. Mỗi batch phải có qualification, consolidation và optimization thích hợp; không giảm chất lượng các frontend đã qualified và không phát sinh computation cho ngôn ngữ không được sử dụng.

## 3. Hành vi sản phẩm Pi

### 3.1. Change-centric, advisory only (PRODUCT-01, PRODUCT-02)

Pi tập trung vào thay đổi đang thực hiện, bao gồm dependencies và các vị trí bị ảnh hưởng trực tiếp hoặc gián tiếp. Ưu tiên lỗi mới, lỗi bị làm nghiêm trọng hơn và inconsistencies liên quan đến thay đổi. Không làm nhiễu agent bằng các lỗi cũ không liên quan.

Codebase-centric analysis toàn workspace như một static analyzer là hướng có thể nghiên cứu ở v1.1/v2 hoặc khi phù hợp; hiện tại pending. Điều này không loại trừ workspace indexing và cross-file analysis cần cho change-centric intelligence.

Code-outline dừng ở **Observe + Advise** đối với semantic intelligence:

- Cung cấp context, declarations, definitions, references và relationships khi được yêu cầu.
- Phân tích thay đổi trước/trong/sau edit và các vấn đề còn tồn tại trước khi task kết thúc, khi có đủ thông tin hữu ích.
- Cảnh báo lỗi, affected locations, stale context/revision; có thể đưa ra structured repair suggestion để agent tự quyết định áp dụng.
- Không chặn edit hoặc agent kết thúc task vì lý do semantic/intelligence; không tự ý sửa source. Trạng thái trung gian của refactor nhiều file không mặc nhiên là lý do can thiệp. Agent chịu trách nhiệm quyết định và thực thi.

**Bảo vệ source integrity cho conflicting source edit:** khi source/file đã thay đổi so với revision mà edit dựa vào và việc tiếp tục edit có nguy cơ ghi đè/sai source, integration được phép bảo vệ concurrent edits bằng cách từ chối edit đó và yêu cầu refresh/verify lại (stale-edit blocking). Cơ chế này phân biệt rõ ba trường hợp: (a) **stale analysis/snapshot** — kết quả phân tích gắn revision cũ bị từ chối; (b) **stale result/candidate** — intelligence trả về không còn khớp source hiện hành và không được trình bày như dữ liệu hiện hành; (c) **conflicting source edit** — thao tác ghi dựa trên revision cũ bị chặn để bảo vệ source integrity. Stale result không được trình bày như dữ liệu hiện hành; việc từ chối trả một kết quả intelligence không hợp lệ khác với việc bảo vệ concurrent source edit. Semantic feedback vẫn advisory-only.

### 3.2. Evidence và feedback (PRODUCT-05)

Cân bằng precision, recall và usefulness. Output phân biệt:

| Trạng thái | Ý nghĩa và chính sách |
|---|---|
| Confirmed | Đủ evidence cho kết luận; ưu tiên automatic feedback khi liên quan đến thay đổi. |
| Candidate | Có dấu hiệu liên quan nhưng chưa đủ evidence; được cung cấp khi hữu ích, phải thể hiện uncertainty. |
| Unknown | Thiếu dữ liệu, vượt coverage hoặc chưa hỗ trợ; không suy đoán thành lỗi hay kết luận code đúng. |

Explicit queries có thể trả cả ba trạng thái. Automatic feedback ưu tiên thông tin ngắn gọn, có vị trí và lý do, đủ hữu ích để agent hành động. Không bỏ sót vị trí quan trọng một cách âm thầm khi bị giới hạn output; hành vi chi tiết thuộc DESIGN. Không có thông tin hữu ích thì im lặng. Không có finding không có nghĩa code chắc chắn đúng.

### 3.3. Pi product gate (PRODUCT-21)

**Hữu ích khi có vấn đề, gần như vô hình khi không có vấn đề.** Pi không được đánh giá bằng số tools, số checker hoặc parity với Pi Lens/LSP.

| Metric | Mandatory | Stretch |
|---|---:|---:|
| Giảm số lỗi còn sót lại so với native Pi | ≥30% | ≥60% |
| Giảm tỷ lệ task thất bại so với native Pi | ≥20% | ≥50% |
| Recall của affected locations | ≥95% | ≥99% |
| False-alert rate trên clean edits | ≤1% | ≤0,1% |
| Token overhead trên clean workflows | ≤5% | 0% |
| Latency overhead trên clean workflows | ≤5% | ≤1% |
| Source bị tự ý thay đổi bởi code-outline | 0 | 0 |
| Semantic feedback/analysis chặn coding workflow | 0 | 0 |
| Conflicting-source-edit protection báo cáo riêng (không tính là semantic feedback) | Báo cáo đầy đủ; không bỏ sót âm thầm | — |

**Detail:** Tối thiểu 55 coding tasks độc lập, ít nhất 5 task cho mỗi ngôn ngữ trong 11 ngôn ngữ hiện tại; tối thiểu 3 lần chạy mỗi task và mỗi điều kiện; ít nhất 2 model có năng lực coding khác nhau. Có workspace thực tế, không chỉ fixtures/seeded errors. Bao gồm clean edits, refactoring, bug fixing, cross-file changes và feature implementation. So sánh matched với native Pi. Kiểm chứng bằng tests và oracle độc lập, không dựa vào báo cáo tự đánh giá của agent. Có qualification tasks độc lập với development tasks.

Mức giảm lỗi/task thất bại là mức giảm tương đối so với baseline (không phải điểm phần trăm). Phải freeze cách tổng hợp, unit đếm lỗi, baseline, seeds/config và cách xử lý baseline bằng 0 trước trial; trường hợp không xác định không tự tính PASS. Báo cáo riêng theo language/workflow/model và tổng hợp. Token, tool-call và latency cost trên task có lỗi phải báo cáo riêng; việc tốn thêm token để sửa đúng lỗi không tự động bị coi là regression.

## 4. Quality gates của intelligence và parser

### 4.1. Evidence & reliability gates (PRODUCT-05)

| Metric | Mandatory | Stretch |
|---|---:|---:|
| Confirmed finding precision | ≥99% | ≥99,9% |
| Error detection recall | ≥90% | ≥98% |
| Relationship candidate recall | ≥95% | ≥99% |
| Relationship candidate precision | ≥90% | ≥98% |
| Clean edit false-alert rate | ≤1% | ≤0,1% |
| False-confirmed symbol resolution | 0 trong bộ qualification | 0 |
| Stale results được trình bày là hiện hành | 0 | 0 |

**Detail:** Đo riêng cho từng ngôn ngữ và nhóm capability thuộc phạm vi cam kết. Corpus phải có code hợp lệ, code lỗi, ambiguous/unsupported cases và realistic workflows; có qualification corpus độc lập. Freeze phạm vi và denominator trước development. Không loại bỏ các ca khó hoặc chưa hỗ trợ khỏi denominator đã freeze. Unknown trong phạm vi cam kết vẫn ảnh hưởng coverage/recall; ngoài phạm vi phải được công khai và không được tính như một kết quả đúng. Không dùng trung bình để che đi frontend yếu.

Precision/recall phải dựa trên oracle: precision = TP/(TP+FP), recall = TP/(TP+FN); confirmed findings và candidate relationships được đánh giá riêng. Clean edit false-alert rate đo tỷ lệ clean edit events phát sinh cảnh báo sai. Phải freeze matching rule, đơn vị đếm, cỡ mẫu, phân loại evidence và cách xử lý denominator rỗng trước qualification. Không coi không phát sinh output hoặc không có mẫu phù hợp là bằng chứng đạt gate.

### 4.2. Parser competitiveness (PRODUCT-06)

Parser là một sản phẩm độc lập, hướng tới **vượt Tree-sitter**, không chỉ về throughput mà còn grammar expressiveness/completeness, error recovery, incremental parsing, memory, queries, mixed-language parsing, grammar development và extensibility. L3–L4 là giá trị bổ sung, không dùng để bù cho parser gate thất bại.

Full parsing, incremental parsing, error recovery, losslessness, structural queries, changed ranges, mixed-language support, custom grammar development và grammar generation là năng lực nền tảng. External scanners/cơ chế tương đương theo nhu cầu; language bindings và ecosystem phát triển dần.

| Metric | Mandatory | Stretch |
|---|---:|---:|
| Grammar coverage | ≥99% | 100% corpus |
| Full parse median latency / baseline | ≤100% | ≤50% |
| Full parse p95 latency / baseline | ≤100% | ≤70% |
| Incremental edit median / baseline | ≤100% | ≤50% |
| Incremental edit p95 / baseline | ≤100% | ≤70% |
| Peak memory / baseline | ≤100% | ≤70% |
| Structural query latency / baseline | ≤100% | ≤50% |
| Error recovery quality | ≥baseline | Vượt baseline |
| Incremental/fresh equivalence | 100% | 100% |
| Lossless reconstruction | 100% | 100% |

**Detail:** So sánh Tree-sitter và grammar versions được pin, workload và corpus tương đương, cùng điều kiện máy và phương pháp đo. Đo riêng từng ngôn ngữ và nhóm workload; full parsing nhanh không bù incremental parsing chậm. Grammar coverage là mức pass trên representative corpus đã freeze, không phải tuyên bố đã phủ 99% mọi cú pháp của ngôn ngữ. Freeze grammar feature inventory, oracle, error recovery rubric, query equivalence, timing/memory boundary và edit distribution trước so sánh. Error recovery phải đo trên input lỗi/incomplete code, không chỉ parse valid code.

Mandatory comparative gates là mức tối thiểu không thua baseline; vượt Tree-sitter là đích dài hạn, cần evidence về lợi thế thực tế qua các stretch metrics và/hoặc các dimensions đã xác định. M5 Gate C và các gate lịch sử còn open không tự đóng bởi một qualification mới nếu chưa đối chiếu đúng contract.

## 5. Runtime, tài nguyên và UX

### 5.1. Pay for what you use & shared runtime (PRODUCT-08, PRODUCT-09)

Parser-only, document intelligence, workspace intelligence và live coding không phải cùng một resource profile. Chỉ tiêu tốn tài nguyên cho capability, dữ liệu và workload đang được sử dụng. Capability không được yêu cầu không kích hoạt computation không cần thiết.

Các integrations chính thức chạy lâu dài (Pi, Neovim, ứng dụng tương tự) phải sử dụng **một shared runtime** trên thiết bị trong cùng môi trường sử dụng/cách ly phù hợp, thay vì tự tạo nhiều engine nền. Hai clients mở cùng workspace và cùng revision chia sẻ dữ liệu hợp lệ; không nhân bản toàn bộ index. Engine đáp ứng hợp nhu cầu của các clients đang hoạt động và thu hồi tài nguyên không còn cần thiết khi clients đóng. Workspace khác nhau và các revisions/buffers khác nhau phải được cách ly chính xác.

Standalone CLI và embedded parser/SDK có thể chạy độc lập, không bắt buộc daemon hay system installation. Quy tắc shared runtime áp dụng cho integrations dài hạn, không cấm developer dùng parser in-process. Cơ chế triển khai, IPC, concurrency, version negotiation và runtime lifecycle thuộc ARCHITECTURE. Phạm vi một runtime không buộc chia sẻ xuyên user/security boundary, host/container hoặc môi trường cách ly khác nhau.

| Gate hành vi | Mandatory |
|---|---|
| Runtime instances | Một shared service trong cùng user session/môi trường tương thích; khởi động đồng thời không tạo duplicate runtime. |
| Workspace sharing | 0 full duplicate indexing cho cùng workspace/revision giữa các clients. |
| Capability isolation | Capability không dùng không kích hoạt computation tương ứng. |
| Client lifecycle | Thu hồi tài nguyên không còn dùng; khi không còn client, giải phóng tài nguyên hoặc tự kết thúc. Persistent cache được quản lý riêng. |
| Resource scaling | Chi phí tăng theo workload thực, không nhân toàn bộ engine theo số clients. |
| Workspace & revision isolation | 0 lẫn dữ liệu workspace hoặc trình bày sai revision. |
| Version conflict | Xử lý minh bạch, không âm thầm tạo shared runtime thứ hai. |

### 5.2. Resource gates (PRODUCT-08, PRODUCT-15, PRODUCT-19)

| Metric | Mandatory | Stretch đề xuất |
|---|---:|---:|
| Idle engine memory | ≤16 MiB | ≤8 MiB |
| Workspace 1k files | ≤32 MiB | ≤16 MiB |
| Workspace 10k files | ≤64 MiB | ≤32 MiB |
| Workspace 50k files | ≤128 MiB | ≤64 MiB |
| General edit p95 | ≤10 ms | ≤3 ms |
| Cross-file impact p95 | ≤20 ms | ≤5 ms |
| 5 MiB document edit p95 | ≤50 ms | ≤15 ms |
| Memory growth sau 100k edits | ≤5% | ≤1% |

Mandatory core resource targets được áp dụng cho 0.1; stretch column chưa được xác nhận riêng. Gate 50k dùng peak/HWM của engine/helper trên scale workload; không đánh đồng logical retained bytes với process memory. Các phép đo parser-only và intelligence phải tách rõ, giữ capability coverage tương đương khi so sánh.

**Detail:** Freeze workload, language mix, source volume, edit distribution, hardware/host profile, capability configuration, process boundary, warm/cold policy, iterations và memory metric. Khi có shared service, tính cả service và adapter cost của clients, báo riêng từng phần; không chuyển chi phí sang process khác để đạt gate. Báo cả peak/retained state và coverage. Không âm thầm giảm capability để đạt RAM hoặc latency. Target 50k ≤128 MiB của 0.1 không thay đổi trạng thái các gate 160 MiB/historical stretch trước đây.

Các mục tiêu định lượng multi-client bổ sung (**Proposed**, chờ owner xác nhận riêng):

| Metric | Mandatory đề xuất | Stretch đề xuất |
|---|---:|---:|
| Thêm client thứ hai, workload giống hệt | RAM tăng ≤10% | ≤3% |
| Idle CPU | ≤0,5% một core | ≤0,1% |
| Memory growth qua 1.000 connect/disconnect cycles | ≤5% | ≤1% |

Gate hành vi shared runtime ở §5.1 vẫn có hiệu lực; các ngưỡng proposed không được tự nâng thành release requirement.

### 5.3. Adaptive resource management (PRODUCT-15)

Tự thích ứng theo tài nguyên khả dụng và nhu cầu đang hoạt động. Ưu tiên UX và interactive work hơn background computation. Thu hồi cache, giảm background work, hủy công việc không còn cần, chuyển sang on-demand hoặc trả partial khi cần. Không đánh đổi correctness để duy trì coverage. Cho phép user cấu hình resource budget dễ dàng.

Mandatory: không vượt hard ceiling đã cấu hình; không để background analysis chặn UI; 0 resource-exhaustion crash/deadlock/silent corruption; 0 partial results không khai báo coverage; tác vụ không còn cần thiết có thể hủy/thu hồi; khôi phục capability khi tài nguyên cho phép. DESIGN/ARCHITECTURE phải cụ thể hóa behavior và phương pháp kiểm thử, không tự biến target thông thường thành hard ceiling hoặc ngược lại.

## 6. Adoption, distribution và ecosystem

### 6.1. Independent ecosystem & migration (PRODUCT-07)

Đi theo công nghệ và ecosystem riêng, hướng tới vượt Tree-sitter nhưng **user phải dễ dùng và dễ chuyển đổi**. Không bắt buộc tương thích Tree-sitter API, ABI, grammar/query format hoặc runtime. Có thể tham khảo/tận dụng grammars, test corpora, query resources và differential testing đúng license. Conversion/migration tooling được nghiên cứu khi có giá trị; không hy sinh core architecture để sao chép ecosystem đối thủ.

Các ngưỡng adoption đề xuất (**Proposed**, owner đã chốt mục tiêu dễ dùng/chuyển đổi, chưa xác nhận riêng các con số):

| Metric | Mandatory đề xuất | Stretch đề xuất |
|---|---|---|
| Tích hợp parser vào ứng dụng mẫu | ≤15 phút | ≤5 phút |
| Chuyển ứng dụng mẫu từ Tree-sitter | ≤60 phút | ≤15 phút |
| Migration feature preservation | 100% feature thuộc phạm vi đã freeze | Tự động hóa phần lớn |
| Documentation examples | 100% chạy được | Kiểm thử tự động toàn bộ |
| Unsupported migration features | Báo cáo đầy đủ | Có hướng thay thế |

Dùng integration workloads đại diện, không chỉ hello-world. Freeze ứng dụng, tính năng, môi trường, điểm bắt đầu và cách tính thời gian; không bắt buộc compatibility adapter. Không phụ thuộc runtime Tree-sitter là quyết định sản phẩm đã chốt.

### 6.2. Distribution & integration (PRODUCT-09)

Code-outline có thể được cài độc lập (engine/runtime/CLI), với Pi extension, Neovim plugin và SDK/library là các thành phần tích hợp. User có thể cài engine riêng hoặc thông qua integration; không phải cài thủ công cả hai. Official integrations có thể cung cấp/cài runtime cần thiết theo quy trình cài đặt được người dùng khởi tạo. Điều này không cho phép tự tải language packages trong lúc phân tích.

Mandatory integration scenarios khi các integrations tương ứng được triển khai: máy chưa có engine vẫn cài và dùng được; cài Pi rồi Neovim hoặc ngược lại đều tái sử dụng shared runtime; concurrent startup không nhân instance; version conflict được xử lý rõ; đóng clients thu hồi tài nguyên; embedded parser không cần system installation. Không bắt buộc các scenarios multi-client/Neovim cho core 0.1.

### 6.3. Extensibility (PRODUCT-10)

**Package-based trước (B), open plugin ecosystem sau (C, pending).** Language packages và query packages có thể phát triển, kiểm thử, phân phối độc lập; không cần fork core. Phân biệt official, qualified và community packages; không ngầm bảo chứng quality của community package. Third-party intelligence/execution plugins chưa thuộc phạm vi hiện tại.

Mandatory gates trong phạm vi package ecosystem: thêm ngôn ngữ không bắt buộc sửa generic core; toolchain và tài liệu phát triển package đầy đủ; package validation độc lập; phân phối không bắt buộc rebuild toàn engine; package lỗi không làm hỏng runtime; package không dùng không kích hoạt computation; versioned contracts, không khóa core vào package format cũ. Public compatibility policy theo release maturity, không cam kết backward compatibility ở 0.1.

### 6.4. Configuration (PRODUCT-16)

Có configuration chính thức, đơn giản, dễ hiểu, defaults hợp lý, advanced settings tùy chọn. Không yêu cầu user hiểu nội bộ engine để sử dụng nhu cầu thông thường. Các integrations chia sẻ config khi phù hợp và cho phép tùy chỉnh riêng. Runtime management tự động; resource management tự thích ứng.

Chỉ sử dụng language packages đã cài. Nếu thiếu, thông báo và hướng dẫn cài đặt; **không tự tải hoặc cài packages**. Mandatory: 100% configuration options có documentation; invalid configuration có lỗi rõ ràng, không crash; không tải package tự động; settings không ảnh hưởng ngoài phạm vi cấu hình. Khả năng quan sát runtime/capabilities/resource usage là yêu cầu UX; chi tiết thuộc DESIGN.

## 7. Privacy, data ownership và platform

### 7.1. Local-first, zero data collection (PRODUCT-17)

Xử lý source và intelligence hoàn toàn local, hoạt động offline. Không thu thập telemetry, usage analytics hoặc bất cứ dữ liệu người dùng nào để gửi ra ngoài. Crash reports nếu có chỉ lưu local. Không có external service bắt buộc. Chính sách của application tích hợp là trách nhiệm riêng của application; code-outline không tự truyền dữ liệu.

Cho phép persistent cache để tránh lặp công việc giữa các sessions. Cache thuộc về user, có freshness validation, giới hạn dung lượng, thu hồi dữ liệu cũ, có thể kiểm tra/xóa/tắt và không làm ảnh hưởng UX.

Mandatory: 100% core functionality hoạt động offline với packages đã cài; 0 telemetry, 0 unauthorized network requests, 0 source/user-data transmission ra ngoài từ code-outline; 0 cross-workspace leakage; 0 stale cache kết quả bị coi là hiện hành; cache corrupt/incompatible không gây crash; user kiểm soát được cache.

### 7.2. Platform support (PRODUCT-18)

Linux là nền tảng chính và có thể là nền tảng duy nhất trong giai đoạn đầu. macOS và Windows là hướng mở rộng khi có điều kiện, không được làm chậm core chỉ để hỗ trợ đồng thời. Hướng tới x86-64/ARM64; WSL, containers, remote development theo nhu cầu. WebAssembly/mobile pending. Chỉ công bố hỗ trợ chính thức khi nền tảng đã qualified; tránh phụ thuộc OS-specific không cần thiết.

## 8. Core evolution, qualification và release

### 8.1. Core consolidation & optimization (PRODUCT-12, PRODUCT-13, PRODUCT-14)

Core vẫn là đối tượng nghiên cứu; không khóa architecture, representation, ownership, execution, API hoặc package format trước khi đủ trưởng thành. Owner-approved architecture vision, 22 technical directions (2026-12-26) và các bổ sung ARCH-02/ARCH-13/ARCH-04 được ghi trong [ARCHITECTURE.md](ARCHITECTURE.md) §0; đó là định hướng kỹ thuật, không phải numerical gates hay subsystem inventory cố định. Kết quả independent architecture review được lưu tại [docs/research/ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md](docs/research/ASTRA-INDEPENDENT-ARCHITECTURE-REVIEW-20261226.md); research log dài hạn ở [docs/research/SYSTEM-WIDE-CORE-LOG.md](docs/research/SYSTEM-WIDE-CORE-LOG.md). Owner decisions: shared machinery/empirical parser strategy competition (ARCH-02); observed source revision tách khỏi successful analysis revision với source integrity độc lập parser cache (ARCH-13); file-level summaries và semantic differences là research baseline, finer dependency tracking chỉ khi có evidence (ARCH-04). Cho phép frontend phát triển riêng để khám phá đặc thù, sau đó có consolidation checkpoint theo batch. Đưa shared machinery đã được chứng minh vào core, giữ specialization khi có evidence; không ép mọi khác biệt thành abstraction chung.

Consolidation quality gates (dùng để thẩm định kết quả, không quyết định chiến lược nghiên cứu):

- Audit 100% frontend hiện có; shared machinery được hợp nhất hoặc có evidence vì sao giữ riêng.
- Generic core không phụ thuộc trực tiếp vào frontend cụ thể; language-specific semantics không được đưa vào core thiếu lý do.
- Không bắt buộc sửa core cho mọi frontend mới. Một giới hạn chung có thể là lý do hợp lệ để tiến hóa core tại checkpoint.
- 100% regression gates tiếp tục pass; không làm suy giảm các performance/resource gates.
- Abstraction mới có giá trị trên nhiều frontend thực tế; evidence cho thấy cải thiện extensibility/complexity hoặc hiệu quả. Không dùng LOC hoặc tỷ lệ code gộp làm mục tiêu thay cho chất lượng.

Nghiên cứu là **system-wide, problem-driven**: điều tra globally, xác định root causes, đánh giá alternatives across layers và liên tục simplify; không chia milestone theo từng fast path hoặc optimization nhỏ. Representation, algorithms, materialization, grammar specialization, ownership và module boundaries vẫn là miền nghiên cứu mở; research được phép thách thức core architecture và phải ưu tiên giải pháp đơn giản đủ dùng thay vì giữ local optimization tạo systemic debt. Nghiên cứu dài hạn dùng research branch riêng, tự do thử nghiệm và consolidation có chủ đích; không tích lũy experimental backends trong production. **Gates xác nhận kết quả, không quyết định implementation strategy và không kết thúc valuable research chỉ vì một target đã đạt.** Mục tiêu chất lượng và các stretch goals vẫn được giữ nguyên; evidence mới phải tuân thủ đúng contract đo lường.

### 8.2. Qualification contract & capability lifecycle (PRODUCT-05, PRODUCT-22)

| Trạng thái | Ý nghĩa |
|---|---|
| Experimental | Đang nghiên cứu hoặc implementation chưa đủ evidence; không bật mặc định như capability chính thức. |
| Qualified | Đạt toàn bộ gates trong phạm vi đã freeze. |
| Supported | Qualified, được tích hợp chính thức và duy trì regression gates. |
| Pending | Chưa thuộc phạm vi phát triển hiện tại. |

Áp dụng cho từng capability và language frontend; một capability có thể qualified trên một ngôn ngữ nhưng experimental trên ngôn ngữ khác. Implementation và seeded test success không đồng nghĩa qualified rộng. Regression phải được sửa hoặc hạ trạng thái minh bạch; không âm thầm bỏ gate.

Owner chốt product goals, acceptance targets, phạm vi và giới hạn. Agent nghiên cứu problem-driven, system-wide: root causes, alternatives across layers, architecture, experiments và implementation; agent được đặt experiment-level hypotheses/gates nhưng không tự thay product/milestone gates. Gates xác nhận kết quả, không quyết định research strategy hay chấm dứt valuable research chỉ vì đã đạt target.

Trước qualification, phải freeze scope, baseline, corpus/workloads, oracle, denominator, sample size, phương pháp đo, điều kiện môi trường và cách xử lý exceptions. Bộ qualification độc lập với development. Báo kết quả per-language, per-capability, per-workload; không dùng aggregate để bù gate riêng thất bại. Evidence phải đủ để tái kiểm chứng. Các điểm chưa đủ detail phải được làm rõ trước khi chạy gate chính thức, không chọn lại sau khi thấy kết quả.

Gate được theo dõi riêng: PASS khi có evidence đúng contract, OPEN/FAIL khi chưa đạt, không tự chuyển thành PASS vì đã cải thiện. Milestone chỉ COMPLETE khi đạt các mandatory gates đã giao; nếu kết thúc trước khi đạt thì PARTIAL và ghi rõ blocker/gap. Gates xác nhận kết quả; chúng không quyết định chiến lược implementation, không thay thế owner direction và không kết thúc valuable research chỉ vì một target đã đạt. Việc đóng campaign/milestone theo assigned gates và owner direction; research direction mới được ưu tiên theo problem/evidence, không theo checklist đóng gate. Quy trình chi tiết và lệnh kiểm thử thuộc AGENTS; số đo/receipts thuộc hồ sơ evidence.

### 8.3. Release strategy (PRODUCT-11, PRODUCT-19)

Version phản ánh product maturity, không phản ánh số commits, experiments hoặc milestones. Không hạ quality gates để release sớm. Không cần tăng minor version vì từng optimization nhỏ; sửa lỗi có thể patch khi cần. Capability, integration hoặc architectural optimization có impact lớn (scale ceiling, hiệu quả, complexity hoặc mở khóa capability) mới là lý do cân nhắc một bước version đáng kể.

| Release | Định hướng |
|---|---|
| Hiện tại | Pre-0.1: nghiên cứu, phát triển, qualification và consolidation. |
| 0.1 | Core đủ vững; chưa cam kết public API backward compatibility. |
| 0.2 | Đưa Pi lên mức sử dụng thực tế, đạt Pi product gates. |
| 0.x tiếp theo | Scale có chọn lọc, tăng capabilities, integrations, ecosystem và stability theo maturity. Neovim sau Pi, chưa ấn định version. |
| 1.0 | Đạt đầy đủ mục tiêu sản phẩm đã cam kết: parser cạnh tranh/vượt Tree-sitter có evidence, L1–L4 đáng tin cậy, language coverage rộng, integrations/UX/ecosystem trưởng thành và resource/privacy contracts. Pending/L5b không mặc định là cam kết 1.0. |

**Core 0.1 — mandatory release gate matrix:**

| Gate group | Điều kiện |
|---|---|
| Language coverage | 11/11 frontend hiện tại đạt L1–L4 contracts và quality gates tương ứng. |
| Grammar & parser competitiveness | Toàn bộ mandatory ở §4.2, bao gồm ≥99% representative corpus cho từng ngôn ngữ. |
| Intelligence reliability | Toàn bộ mandatory ở §4.1 trong phạm vi L1–L4; L5a chỉ công nhận capability đã qualified, không bắt buộc phủ toàn bộ. |
| Resource efficiency | Toàn bộ mandatory core targets ở §5.2, gồm 50k ≤128 MiB, general edit p95 ≤10 ms, 5 MiB p95 ≤50 ms và 100k edit growth ≤5%. |
| Consolidation & extensibility | Audit và consolidation cả 11 frontend theo §8.1; bảo đảm shared machinery, khả năng mở rộng và language independence. |
| Correctness & reliability | 100% regression gates hiện hành, losslessness/fresh equivalence và không stale results/silent corruption/crash trong phạm vi qualification. |
| Internal stability | Core đúng, nhất quán, hiệu quả và có khả năng tiến hóa. Không bắt buộc public API compatibility ở 0.1. |

Pi, Neovim và shared-service integration không phải release gate của 0.1. Core vẫn phải độc lập, local-first và tuân thủ các nguyên tắc sản phẩm áp dụng. 0.2 kế thừa core gates, bổ sung §3.3 và các integration contracts áp dụng cho Pi; chưa buộc hoàn thành Neovim để release Pi. Release scope/gates cho các bước sau do owner chốt trước khi thực thi.

## 9. Pending và ranh giới quyết định

Không thuộc phạm vi phát triển hiện tại: codebase-centric proactive analysis toàn workspace; L5b/compiler-grade semantics và LSP parity; third-party execution/intelligence plugins; Neovim trước Pi; WASM/mobile. Không phải mục tiêu sản phẩm: embedding/retrieval engine thay zg, phụ thuộc runtime Tree-sitter, tự ý sửa/chặn coding, tự tải language packages hoặc thu thập dữ liệu user.

Các điểm còn cần quyết định hoặc cụ thể hóa, không được agent tự hợp thức hóa thành cam kết:

- Danh sách và tiêu chí độ bao phủ ngôn ngữ dài hạn cho 1.0; thứ tự batch sau 11 frontend.
- Exact capability contracts L1–L4 theo ngôn ngữ, representative corpus, oracle/rubric và sample sizes cho các gate chưa có detail đầy đủ. DESIGN định nghĩa output; milestone scope freeze qualification details, owner xác nhận trước thực thi.
- Các ngưỡng adoption, multi-client và resource stretch đánh dấu Proposed. Mục tiêu hành vi tương ứng đã được chốt.
- Cơ chế packaging/runtime discovery, isolation, API/package compatibility, cache/storage, editor interactions, provider ordering/fallback và timing cụ thể: DESIGN/ARCHITECTURE nghiên cứu dựa trên source, không khóa ở PRODUCT. Neovim coexistence vẫn mở. Thời điểm ổn định public API, mở plugin ecosystem và mở các platform phụ chưa chốt.

Owner đã xác nhận hướng từ `80bf037`: giữ stale-edit blocking cho conflicting source edit/source integrity, semantic intelligence vẫn advisory-only; giữ L5a default ON để kiểm thử và qualification trên implementation hiện tại (chưa tự động coi là Qualified); giữ nguyên resource, language, grammar và intelligence reliability targets. Các implementation/gap còn lại phải được đối chiếu bằng evidence đúng contract; giữ nguyên evidence và trạng thái các gate lịch sử cho tới khi qualification đúng contract chứng minh khác đi.
