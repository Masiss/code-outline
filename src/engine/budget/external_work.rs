use super::{NATIVE_DEPTH_CEILING, ParseBudget, WorkCounters};

impl ParseBudget {
    /// Merge work from a nested parse performed under a remainder of this
    /// budget. Retain attempted work and halt on any aggregate limit hit.
    pub(crate) fn merge_work(&mut self, work: &WorkCounters) -> bool {
        if self.halted {
            return false;
        }
        self.work_counters.merge(work);
        if self.work_counters.tokens > self.limits.max_tokens {
            return self.exhaust("max_tokens");
        }
        if self.work_counters.steps > self.limits.max_steps {
            return self.exhaust("max_steps");
        }
        if self.work_counters.nodes > self.limits.max_nodes {
            return self.exhaust("max_nodes");
        }
        if self.work_counters.inspected_bytes > self.limits.max_inspected_bytes {
            return self.exhaust("max_inspected_bytes");
        }
        if self.work_counters.recovery_attempts > u64::from(self.limits.max_recovery_attempts) {
            return self.exhaust("max_recovery_attempts");
        }
        if self.work_counters.max_depth > self.limits.max_depth.min(NATIVE_DEPTH_CEILING) {
            return self.exhaust("max_depth");
        }
        true
    }
}
