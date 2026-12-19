version_label = f"v{1}"
charset = "|"
def render(total, best, width):
    simple = f"{total}: {best}"
    multi = f"head {total} mid {best} tail"
    nested = f"outer {f'inner {total}'} end"
    braced = f"value { {1: 2}[1] }"
    formatted = f"{total:04d}"
    escaped = f"literal {{brace}} {best}"
    return simple
footer = "done"
