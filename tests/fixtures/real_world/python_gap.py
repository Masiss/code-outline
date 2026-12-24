def classify(value):
    match value:
        case int() if value > 0:
            return "positive"
        case _:
            return "other"
