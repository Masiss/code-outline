def classify(values):
    match values:
        case [first, *rest]:
            return first
        case {"kind": kind, **extra}:
            return kind
        case _:
            return None
def f(items):
    if (n := len(items)) > 0:
        return n
    print((m := 2))
    values = [(x := 1), x]
    return values
