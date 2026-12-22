#include <cstddef>
#include <vector>

namespace demo::inventory {

template <typename T>
struct Box {
public:
    explicit Box(T value) : value_(value) {}
    T get() const { return value_; }
    void set(T value) { value_ = value; }
private:
    T value_;
};

enum class Kind : unsigned char { Ready, Busy = 4 };

class Store {
public:
    Store() = default;
    int count() const;
    template <typename T>
    void add(Box<T> item) { items_.push_back(item); }
private:
    std::vector<int> items_;
};

int Store::count() const
{
    int total = 0;
    for (const auto &item : items_) {
        total += item;
    }
    return total;
}

using StorePtr = Store *;

template <typename T>
T identity(T value) { return value; }

}  // namespace demo::inventory
