# MEMORY — Phase 12 Core Execution Roadmap & Working Decisions

> Project-local working memory summary. Created 2026-12-17 in repository root per
> owner instruction; this supersedes the older Phase 12 grammar-dev research-direction
> summary in the global memory (which was an earlier F2/F3 checkpoint, not this
> ordered execution roadmap). The canonical detailed roadmap with status/exit
> criteria/evidence links lives at `docs/CORE-ROADMAP-20261217.md`; handoff at
> `docs/HANDOFF-20261217.md`.

## 1. Baseline đã xong v0 (không làm lại; chỉ ghi gap còn lại)

- **Shared logical state contract + exactness harness (v0)**:
  - `LogicalParseState` + validate invariants; stateful pause/resume reference execution;
  - exact outcome comparison harness and standard exactness suite (valid/malformed/
    recovery/limits/GLR/branch cap);
  - evidence: `docs/CORE-CONTRACTS.md` C13, `docs/CORE-IMPLEMENTATION-20261216.md` §8,
    `tests/core_grammar_kernel_contract.rs` passing.
  - **Gap:** kernel chưa có arbitrary mid-parse handoff/pause-resume dùng
    `LogicalParseState`; kernel hiện chỉ fallback reference khi structure-invalid từ
    đầu và handoff sang GLR qua `enter_glr` tại conflict. Đưa vào F2 track.
- **Shared kernel v0 — đúng 3 toggle**:
  - `predecode` (một 64-bit packed candidate + canonical decode fallback),
    `constant_goto` (reachable predecessor domain), `cached_top` (`DeferredTopStack`);
  - 8 tổ hợp A–H exact với reference trên standard suite + malformed/overflow table;
  - 7 layout L0–L6 cũ không còn là roadmap; chỉ thêm encoding thứ hai nếu candidate
    đầu bị dominated;
  - evidence: `docs/CORE-CONTRACTS.md` C13, `docs/CORE-QUALIFICATION-20261217.md`
    §2.2.4, `tests/core_grammar_kernel_v0.rs`.
  - **F2 gate vẫn OPEN**; kernel v0 chưa phải backend mặc định.
- **Direct semantic instrumentation v0**:
  - `SemanticProfile` + `parse_semantic_profiled` + `validate_ownership_profiled`;
  - đã đo digest calls/bytes, child scans, field lookup, node index, used-production
    inserts, branch clone prefix work, validation counters;
  - evidence: `docs/CORE-QUALIFICATION-20261217.md` §2.2.8,
    `receipts/attribution-20261217/profile_counters.txt`,
    `receipts/glr-recovery-incremental-20261217/profile_branch_clone.txt`.
- **CoreTree feasibility fixture nhỏ (exploratory, chưa phải Stage 3 gate)**:
  - minimal `GrammarSchemaBinding`, direct bottom-up GreenNode fixture, transparent
    production, EventBuffer parity cho fixture nhỏ, trivia WS parity, recovery
    artifact, minimal Arc-sharing splice, branch-fork allocation measurement;
  - evidence: `examples/e1_coretree_feasibility.rs`,
    `examples/coretree_support/fixture.rs`,
    `receipts/coretree-feasibility-20261217/`.
  - **Chưa phải feasibility trên JS/Python schema thật.**

## 2. Thứ tự chính thức từ bây giờ

### Stage 1 — Đóng baseline measurement (nhỏ, không đổi representation)
- Chuyển scaling harness sang dùng `SemanticProfile` counters thay cho proxy
  `sum(node.span.len())`.
- Ghi rõ counter còn thiếu (destructor/deallocation, representation transition,
  một số bounds/ID checks); không cố đo mọi thứ nếu không cần cho quyết định.
- **Exit:** một receipt Stage 1 đủ tin cậy; không quyết định nào dựa trên proxy mơ hồ.

### Stage 2 — Chốt decision/contract, không tối ưu SemanticTree
- Chốt invariant cho reuse evidence, phân biệt:
  - Content identity;
  - Structural identity;
  - Reuse eligibility (lexical state, parser entry/continuation, boundaries, context).
- Hash equality không phải bằng chứng tuyệt đối cho reuse correctness.
- **Defer** digest algorithm/Merkle, finalize clone, capacity slack và compact
  `SemanticNode` layout cho đến sau Stage 3 quyết định representation.
- Chỉ giữ optimization thực sự representation-independent nếu có.
- **Exit:** decision record rõ làm gì / defer gì / vì sao.

### Stage 3 — CoreTree direct integration feasibility (việc coding chính tiếp theo)
- Chọn một schema thật (JS hoặc Python subset) + hoàn thiện
  `GrammarSchemaBinding` tối thiểu cho schema đó.
- Direct bottom-up CoreTree construction + construction scaffold nhẹ:
  - không phải mọi reduction tạo GreenNode (`Transparent` được phép);
  - fields/kinds/trivia/recovery;
  - pending trivia/children;
  - entry/exit state + external reuse descriptors nằm ngoài CoreTree.
- Đo parity theo đúng loại:
  - recognition/recovery/limits/GLR outcomes ↔ reference generated executor;
  - production node kinds/fields/trivia/flags/lossless ↔ production tree
    contract/EventBuffer path tương đương;
  - incremental reuse ↔ full reparse + production reuse protocol;
  - semantic spike chỉ là oracle khi cùng semantic contract, không ép cây của
    procedural frontend và generated grammar giống hệt nhau nếu schema không yêu cầu.
- Đo chi phí CoreTree: Arc/Box allocation, refcount/fork/merge/discard, absolute
  offset walk, external reuse collection/validation, pending buffers.
- **Exit:** kết luận CoreTree direct + scaffold đủ / thiếu capability cụ thể nào /
  có buộc sửa CoreTree không; chưa triển khai full engine.

### Stage 4–5 — Thí nghiệm trên target đã được chọn
Chỉ mở sau khi Stage 3 có kết luận:
- node construction/ownership validation hoặc thay đổi CoreTree tối thiểu nếu cần;
- GLR branch-local scaffold/sharing tối thiểu: không deep-copy subtree đã hoàn
  thành; đo stack/pending children (Arc sharing không tự giải quyết hai phần này);
- incremental sharing/splice tối thiểu và reuse invariants/lifetime:
  external descriptor collection/validation, snapshot sharing/reclaim;
  **chưa làm full incremental engine**;
- chọn representation theo Pareto frontier (performance, memory, complexity,
  correctness/invariants); không freeze vội.

### Stage 6 — Production integration + qualification đầy đủ
- Tích hợp F3 production tree/CoreTree/Frontend/SyntaxEvent/reuse session.
- Incremental execution thực sự + long-history memory reclamation.
- Qualification đầy đủ: parity, recovery, GLR, limits, resources,
  projection/included ranges, performance/memory, receipts.

## 3. Track song song — F2 (không chặn Stage 1–4)

- Đóng gap arbitrary logical-state handoff của kernel nếu cần cho fallback contract.
- Tiếp tục nghiên cứu **work amplification** (không chỉ compact representation/
  selective codegen): actions/token, instructions/token, dependent loads, dispatch,
  stack reads/writes, action fetch lặp, bounds/checks, token-stream cost.
- Reprofile sau shared kernel rồi mới chọn optimization tiếp; fusion chỉ là một
  candidate.
- Chỉ thêm encoding/layout/codegen mới khi có bằng chứng; không mở lại 7 layout.
- F2 gate chỉ đóng khi đạt qualification so với procedural; hiện vẫn OPEN.

## 4. Không làm trong roadmap mới

- Không tối ưu sâu `SemanticNode` 168 B khi CoreTree direct chưa được đánh giá.
- Không chốt/thuật toán digest (Merkle hay cách khác) trước Stage 2 invariant +
  Stage 3 quyết định.
- Không chọn SemanticTree làm backing storage sớm; không double-construct
  SemanticTree rồi chuyển sang CoreTree nếu direct/scaffold khả thi.
- Không tự động bỏ metadata suy ra nếu lưu thêm giảm computation đáng kể.
- Không triển khai full incremental/GLR shared engine trước Stage 3.
- Không redesign token AoS/SoA nếu chưa có attribution trên production lexer cho
  thấy token stream là nút thắt.
- Không optimize recovery khi stress malformed chưa cho thấy amplification.
- Không mở rộng coverage Python/JS/TS ngoài nhu cầu kiểm chứng core.
- Không hạ qualification gate, không freeze representation/contract sớm, không merge/
  push/publish nếu chưa được phép.
- Mỗi checkpoint phải có scope/non-goals/exit evidence; không gộp stage như lần
  trước (stage 3 + một phần stage 5 trong cùng checkpoint).

## 5. Trạng thái hiện tại (2026-12-17)

| Stage | Trạng thái |
|---|---|
| Baseline: logical state contract + exactness harness | Done v0 (kernel arbitrary handoff còn gap, F2 track) |
| Baseline: kernel v0 3 toggle | Done v0; F2 gate OPEN |
| Baseline: direct instrumentation | Done v0; scaling harness chưa chuyển hết sang profile |
| Stage 1 | In progress / gần đóng |
| Stage 2 | Chưa đóng; chủ yếu là decision record defer SemanticTree optimization |
| Stage 3 | Chưa chính thức; mới có fixture nhỏ exploratory |
| Stage 4–5 | Chưa bắt đầu chính thức; có exploratory probes trivia/recovery/reuse/fork |
| Stage 6 | Chưa bắt đầu |
| F2 track | Kernel v0 + counters có; work amplification/F2 gate còn mở |

## 6. Evidence / docs liên quan

- `docs/CORE-ROADMAP-20261217.md` — canonical roadmap (stage/status/exit/evidence).
- `docs/HANDOFF-20261217.md` — current checkpoint handoff.
- `docs/CORE-CONTRACTS.md` — C13 shared logical state/exactness, C14 binding/parity,
  freeze deferred.
- `docs/CORE-IMPLEMENTATION-20261216.md` — §8 shared state/kernel v0, §9 kernel
  stress/F3 mode probe, §10 attribution, §11 scalability/redundancy, §12 instrumentation
  + CoreTree feasibility.
- `docs/CORE-QUALIFICATION-20261217.md` — §2.2.4–2.2.8 qualification evidence.
- `docs/CORE-PERF-METHODOLOGY-20261217.md` — measurement protocol/hardware counters.
- `docs/CORE-PLAN.md` — Phase 12 master plan P0–P8 (long-term; not this stage order).

## 7. Next concrete action

1. Ghi/duy trì roadmap này trong `MEMORY.md` (project-local) — đã làm.
2. Đóng Stage 1: cập nhật scaling harness dùng direct profile counters + receipt.
3. Chốt Stage 2 decision record (reuse invariant, defer SemanticNode optimization).
4. Bắt đầu Stage 3: schema thật JS/Python subset + GrammarSchemaBinding + direct
   CoreTree feasibility; giữ fixture hiện tại làm exploratory evidence, không mở
   rộng thêm trước khi Stage 3 có exit criteria.
