use super::*;

pub(super) fn js_binary_bp(terminal: u16, terms: Terms) -> Option<(u8, u8)> {
    if terminal == terms.or_or {
        Some((4, 5))
    } else if terminal == terms.and_and {
        Some((6, 7))
    } else if terminal == terms.eq || terminal == terms.neq {
        Some((8, 9))
    } else if terminal == terms.lt
        || terminal == terms.gt
        || terminal == terms.le
        || terminal == terms.ge
    {
        Some((10, 11))
    } else if terminal == terms.plus || terminal == terms.minus {
        Some((12, 13))
    } else if terminal == terms.star || terminal == terms.slash || terminal == terms.percent {
        Some((14, 15))
    } else if terminal == terms.assign
        || terminal == terms.plus_assign
        || terminal == terms.minus_assign
        || terminal == terms.star_assign
        || terminal == terms.slash_assign
        || terminal == terms.percent_assign
    {
        Some((2, 2))
    } else {
        None
    }
}

pub(super) fn py_binary_bp(terminal: u16, terms: Terms) -> Option<(u8, u8)> {
    if terminal == terms.or {
        Some((2, 3))
    } else if terminal == terms.and {
        Some((4, 5))
    } else if terminal == terms.eq
        || terminal == terms.neq
        || terminal == terms.lt
        || terminal == terms.gt
        || terminal == terms.le
        || terminal == terms.ge
        || terminal == terms.in_
        || terminal == terms.is_
    {
        Some((6, 7))
    } else if terminal == terms.pipe {
        Some((8, 9))
    } else if terminal == terms.caret {
        Some((10, 11))
    } else if terminal == terms.amp {
        Some((12, 13))
    } else if terminal == terms.shift_left || terminal == terms.shift_right {
        Some((14, 15))
    } else if terminal == terms.plus || terminal == terms.minus {
        Some((16, 17))
    } else if terminal == terms.star
        || terminal == terms.slash
        || terminal == terms.slash_slash
        || terminal == terms.percent
        || terminal == terms.at
    {
        Some((18, 19))
    } else if terminal == terms.star_star {
        Some((21, 20))
    } else {
        None
    }
}

pub(super) fn is_js_sync(terminal: u16, terms: Terms) -> bool {
    matches!(
        terminal,
        value if value == terms.semi
            || value == terms.var
            || value == terms.let_
            || value == terms.const_
            || value == terms.function
            || value == terms.class
            || value == terms.if_
            || value == terms.while_
            || value == terms.return_
            || value == terms.for_
            || value == terms.do_
            || value == terms.switch_
            || value == terms.try_
            || value == terms.throw_
            || value == terms.break_
            || value == terms.continue_
    )
}

pub(super) fn is_py_sync(terminal: u16, terms: Terms) -> bool {
    matches!(
        terminal,
        value if value == terms.newline
            || value == terms.dedent
            || value == terms.def
            || value == terms.class
            || value == terms.if_
            || value == terms.while_
            || value == terms.for_
            || value == terms.return_
            || value == terms.pass
            || value == terms.import
            || value == terms.from
            || value == terms.with_
            || value == terms.try_
            || value == terms.except_
            || value == terms.finally_
            || value == terms.raise_
            || value == terms.assert_
            || value == terms.break_
            || value == terms.continue_
    )
}
