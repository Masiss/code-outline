def classify(values):
    match values:
        case [first, *rest]:
            return first
        case {"kind": kind, **extra}:
            return kind
        case _:
            return None


def render(items, width):
    if (n := len(items)) > 0:
        print((m := n + 1))
        return f"{n:{width}} {m!r:>{width}}"
    return """triple
quoted"""


async def collect(values):
    try:
        return [item async for item in values]
    except* ValueError:
        return []
    except* TypeError as err:
        print(err)
        return []


def generic[T](value: T) -> T:
    return value

class GenericBox[T]:
    pass

type PairAlias[A, B] = tuple[A, B]
