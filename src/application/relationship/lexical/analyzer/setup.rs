//! Analyzer construction and initial parameter binding setup.

use super::super::super::decl_ref::DeclarationRef;
use super::*;

impl<'s, 't, 'c> Analyzer<'s, 't, 'c> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new<D: DeclarationRef>(
        source: &'s str,
        language: Language,
        tokens: TokenSlice<'t>,
        declarations: &[D],
        mut skipped: SkippedMask,
        import_bindings: HashMap<String, ()>,
        limits: RelationshipLimits,
        compute_argument_shape: bool,
        usage_capacity: usize,
        cancel: Option<CancelToken>,
        usage_consumer: Option<&'c mut dyn FnMut(RawUsage<'s>)>,
    ) -> Self {
        let max_bindings = limits.max_bindings_per_file;
        let max_name_bytes = limits.max_name_bytes;
        let mut declaration_names: Vec<(u32, u32)> = declarations
            .iter()
            .map(|declaration| (declaration.name_range().start, declaration.name_range().end))
            .collect();
        if !declaration_names.windows(2).all(|pair| pair[0] <= pair[1]) {
            declaration_names.sort_unstable();
        }
        declaration_names.dedup();
        let decl_ranges: Vec<(u32, u32)> = declarations
            .iter()
            .map(|declaration| (declaration.range().start, declaration.range().end))
            .collect();
        let mut decl_order: Vec<(u32, u32, usize)> = declarations
            .iter()
            .enumerate()
            .map(|(index, declaration)| (declaration.range().start, declaration.range().end, index))
            .collect();
        if !decl_order.windows(2).all(|pair| {
            (pair[0].0, std::cmp::Reverse(pair[0].1)) <= (pair[1].0, std::cmp::Reverse(pair[1].1))
        }) {
            decl_order.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
        }
        let mut decl_scopes = DeclScopeRanges::with_declarations(declarations.len());
        let mut parameter_scratch: Vec<(u32, u32)> = Vec::new();
        let mut bindings = Vec::new();
        let mut bindings_truncated = false;
        let mut nested_ranges = Vec::new();
        let monotonic_signatures = declarations
            .iter()
            .zip(declarations.iter().skip(1))
            .all(|(left, right)| left.signature_range().start <= right.signature_range().start);
        let mut signature_cursor = 0usize;
        for (index, declaration) in declarations.iter().enumerate() {
            if monotonic_signatures {
                let signature_start = declaration.signature_range().start;
                let signature_end = declaration.signature_range().end;
                while signature_cursor < tokens.len()
                    && tokens.at(signature_cursor).end <= signature_start
                {
                    signature_cursor += 1;
                }
                let range_start = signature_cursor;
                let mut range_end = range_start;
                while range_end < tokens.len() && tokens.at(range_end).start < signature_end {
                    range_end += 1;
                }
                parameter_names_for_declaration_in_range_into(
                    source,
                    language,
                    tokens,
                    declaration,
                    range_start,
                    range_end,
                    &mut parameter_scratch,
                );
                if !parameter_scratch.is_empty() {
                    let mut parameter_cursor = 0usize;
                    for token_index in range_start..range_end {
                        let token = tokens.at(token_index);
                        while parameter_cursor < parameter_scratch.len()
                            && parameter_scratch[parameter_cursor].1 <= token.start
                        {
                            parameter_cursor += 1;
                        }
                        if parameter_scratch
                            .get(parameter_cursor)
                            .is_some_and(|&(start, end)| token.start < end && token.end > start)
                        {
                            skipped.set(token_index);
                        }
                    }
                }
            } else {
                parameter_names_for_declaration_into(
                    source,
                    language,
                    tokens,
                    declaration,
                    &mut parameter_scratch,
                );
            }
            for &(start, end) in &parameter_scratch {
                let Some(name) = source.get(start as usize..end as usize) else {
                    bindings_truncated = true;
                    continue;
                };
                if bindings.len() < max_bindings && name.len() <= max_name_bytes {
                    bindings.push(RawBinding {
                        kind: BindingKind::Parameter,
                        range: ByteRange { start, end },
                        scope_range: ByteRange {
                            start: declaration.range().start,
                            end: declaration.range().end,
                        },
                        type_name: None,
                        callable: None,
                    });
                } else {
                    bindings_truncated = true;
                }
                decl_scopes.push_initial(index, ByteRange { start, end });
            }
        }
        if !monotonic_signatures && !decl_scopes.ranges.is_empty() {
            let sorted_copy;
            let parameter_ranges: &[ByteRange] =
                if decl_scopes.ranges.is_sorted_by_key(|range| range.start) {
                    &decl_scopes.ranges
                } else {
                    sorted_copy = {
                        let mut ranges = decl_scopes.ranges.clone();
                        ranges.sort_unstable_by_key(|range| range.start);
                        ranges
                    };
                    &sorted_copy
                };
            let mut cursor = 0usize;
            for (token_index, token) in tokens.iter().enumerate() {
                while cursor < parameter_ranges.len() && parameter_ranges[cursor].end <= token.start
                {
                    cursor += 1;
                }
                if let Some(range) = parameter_ranges.get(cursor)
                    && token.start < range.end
                    && token.end > range.start
                {
                    skipped.set(token_index);
                }
            }
        }
        if is_js_like(language) {
            nested::collect_nested_bindings(
                source,
                language,
                tokens,
                &mut skipped,
                &mut bindings,
                &mut bindings_truncated,
                max_bindings,
                max_name_bytes,
                &decl_ranges,
                &declaration_names,
                &mut nested_ranges,
                cancel.as_ref(),
            );
        }
        Self {
            source,
            language,
            tokens,
            skipped,
            import_bindings,
            decl_scopes,
            root_bindings: HashMap::new(),
            brace_scopes: vec![HashMap::new()],
            brace_scope_starts: vec![0],
            brace_scope_bindings: vec![Vec::new()],
            brace_scope_functions: vec![false],
            bindings,
            bindings_truncated,
            max_bindings,
            max_name_bytes,
            declaration_names,
            decl_ranges,
            decl_order,
            decl_stack: Vec::new(),
            decl_cursor: 0,
            usages: Vec::with_capacity(usage_capacity),
            site_usages: VecDeque::new(),
            usage_consumer,
            round_depth: 0,
            square_depth: 0,
            nested_ranges,
            compute_argument_shape,
            cancel,
        }
    }
}

pub(super) fn site_usages<'s>(
    source: &'s str,
    name_ranges: &[ByteRange],
    limits: RelationshipLimits,
) -> Vec<RawUsage<'s>> {
    let mut site_usages = Vec::new();
    for range in name_ranges {
        if let Some(name) = source.get(range.start as usize..range.end as usize)
            && !name.is_empty()
            && name.len() <= limits.max_name_bytes
        {
            site_usages.push(RawUsage {
                name,
                start: range.start,
                end: range.end,
                qualified: false,
                qualifier: Vec::new(),
                call: false,
                hint: RawHint::ImportedCandidate,
                argument_count: None,
                argument_literals: crate::application::relationship::types::ArgumentLiterals::empty(
                ),
                argument_spans: Vec::new(),
            });
        }
    }
    site_usages.sort_by_key(|usage| usage.start);
    site_usages
}

impl<'s, 't, 'c> Analyzer<'s, 't, 'c> {
    pub(super) fn prepare_site_usages(&mut self, site_usages: Vec<RawUsage<'s>>) {
        self.site_usages = site_usages.into();
    }

    fn emit_usage(&mut self, usage: RawUsage<'s>) {
        if let Some(consumer) = self.usage_consumer.as_mut() {
            consumer(usage);
        } else {
            self.usages.push(usage);
        }
    }

    pub(super) fn drain_site_usages(&mut self) {
        while let Some(site) = self.site_usages.pop_front() {
            self.emit_usage(site);
        }
    }

    pub(super) fn push_usage(&mut self, usage: RawUsage<'s>) {
        while self
            .site_usages
            .front()
            .is_some_and(|site| site.start < usage.start)
        {
            let site = self
                .site_usages
                .pop_front()
                .expect("site usage checked above");
            self.emit_usage(site);
        }
        self.emit_usage(usage);
    }
}
