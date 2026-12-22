def classify(value):
    match value:
        case Point(x, y):
            return x + y
        case Point(x=coordinate, y=[first, *rest]):
            return coordinate + first
        case model.Event(name=label, payload={"id": event_id}):
            return label, event_id
        case Box(inner=Point(x, y)):
            return x, y
        case Pair(first, second,):
            return first, second
        case Result(value=1 | 2):
            return "small"
        case Point():
            return None


def unchanged(value):
    return value
