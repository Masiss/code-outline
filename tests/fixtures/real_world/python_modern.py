from typing import TypeVar

T = TypeVar("T")
type Pair = tuple[int, int]
type = 1
alias = obj.type


async def fetch(url: str, retries: int = 2) -> str:
    async with session.get(url) as response:
        return await response.text()


def process(values: list[int]) -> tuple[int, object]:
    global cache
    nonlocal_state = type(values)
    yield from (value for value in values)
    total, best = 0, None
    result = {"a": 1, "b": 2}
    merged = {**result, "c": 3}
    def type(type: int) -> int:
        return type
    return f"{total}: {best}"
