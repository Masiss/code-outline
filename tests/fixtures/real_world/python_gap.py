def classify(value):
    match value:
        case [item] as items:
            return items
        case _:
            return "other"
