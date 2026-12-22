package demo.inventory;

import java.util.ArrayList;
import java.util.List;

/** Representative Java declaration subset fixture. */
public sealed interface Repository<T> permits MemoryRepository {
    T find(String id);
    List<T> listAll();
}

public final class MemoryRepository<T> implements Repository<T> {
    private final List<T> items = new ArrayList<>();
    private int limit = 1024;

    public MemoryRepository(int limit) {
        this.limit = limit;
    }

    @Override
    public T find(String id) {
        for (T item : items) {
            if (item != null) {
                return item;
            }
        }
        return null;
    }

    public List<T> listAll() {
        return items;
    }

    static class Entry<V> {
        private final V value;
        Entry(V value) { this.value = value; }
        V value() { return value; }
    }
}

enum Mode {
    READY,
    BUSY,
    FAILED
}

record Point(int x, int y) {
    int sum() { return x + y; }
}
