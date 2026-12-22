using System;
using System.Collections.Generic;

namespace Demo.Inventory;

[AttributeUsage(AttributeTargets.Class)]
public sealed class AuditedAttribute : Attribute
{
    public string Name { get; }
    public AuditedAttribute(string name) { Name = name; }
}

[Audited("store")]
public sealed class Store<TKey, TValue> where TKey : notnull
{
    private readonly Dictionary<TKey, TValue> _items = new();
    public int Count => _items.Count;
    public TValue this[TKey key]
    {
        get => _items[key];
        set => _items[key] = value;
    }
    public bool TryGet(TKey key, out TValue? value) => _items.TryGetValue(key, out value);
    public async System.Threading.Tasks.Task<int> CountAsync()
    {
        await System.Threading.Tasks.Task.Yield();
        return Count;
    }
}

public enum Status { Ready, Busy = 2 }

public record Item(string Name, int Size);

public interface IRepository<T>
{
    T? Find(string id);
}
