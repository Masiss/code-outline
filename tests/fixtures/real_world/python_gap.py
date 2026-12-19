def classify(values):
    match values:
        case [first, *rest]:
            return first
        case {"kind": kind, **extra}:
            return kind
        case _:
            return None
    total := len(values)
