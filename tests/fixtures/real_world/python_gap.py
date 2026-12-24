def classify(values):
    try:
        return [item async for item in values]
    except* ValueError:
        return None
